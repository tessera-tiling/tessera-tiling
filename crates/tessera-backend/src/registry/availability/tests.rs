// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use BackendOperation as Op;

#[test]
fn enumeration_alone_grants_inspection_and_the_facts_each_page_carries() {
    let plain = OperationSet::from_slice(&[Op::WindowObserve]);
    assert_eq!(
        kwin_script_operations(plain),
        plain,
        "nothing is granted without enumeration"
    );

    let enumerated = OperationSet::from_slice(&[Op::WindowEnumerate]);
    assert_eq!(
        kwin_script_operations(enumerated),
        OperationSet::from_slice(&[
            Op::WindowEnumerate,
            Op::WorkspaceEnumerate,
            Op::WorkspaceObserve,
            Op::WindowInspect,
            Op::PointerRead,
            Op::WindowSizeLimitsRead,
        ])
    );

    assert_eq!(remote_inventory_probe(OperationSet::empty()), None);
    assert_eq!(
        remote_inventory_probe(plain).map(|probe| probe.operations()),
        Some(plain)
    );
    assert_eq!(
        remote_inventory_probe(enumerated).map(|probe| probe.operations()),
        Some(enumerated.with(Op::WindowInspect))
    );
}

#[test]
fn permission_alone_decides_what_is_degraded_and_what_is_withheld() {
    let features = MacOsFeatures {
        trusted: false,
        observes: true,
        hotkeys: true,
        pick: true,
        pointer: true,
    };
    let untrusted = macos_probe(features);
    assert_eq!(
        untrusted.degraded_operations(),
        [
            (
                Op::WindowMove,
                DegradedReason::InputControlPermissionMissing
            ),
            (
                Op::WindowInspect,
                DegradedReason::InputControlPermissionMissing
            ),
        ]
    );
    let withheld: Vec<_> = untrusted
        .unavailable_reasons()
        .iter()
        .filter(|(_, reason)| *reason == UnsupportedReason::PermissionRequired)
        .map(|(operation, _)| *operation)
        .collect();
    assert_eq!(
        withheld,
        [
            Op::WindowMove,
            Op::WindowResize,
            Op::WindowFocusRequest,
            Op::WindowMinimize,
            Op::WindowFullscreen,
            Op::WindowPick,
            Op::OutputObserve,
        ],
        "trust withholds exactly these seven"
    );

    let trusted = macos_probe(MacOsFeatures {
        trusted: true,
        ..features
    });
    assert!(trusted.degraded_operations().is_empty());
    assert!(
        trusted
            .unavailable_reasons()
            .iter()
            .all(|(_, reason)| *reason != UnsupportedReason::PermissionRequired),
        "trust removes the permission refusals"
    );
    let by_reason = |reason: UnsupportedReason| -> Vec<_> {
        trusted
            .unavailable_reasons()
            .iter()
            .filter(|(_, declared)| *declared == reason)
            .map(|(operation, _)| *operation)
            .collect()
    };
    assert_eq!(
        by_reason(UnsupportedReason::NoPublicMaximizeApi),
        [Op::WindowMaximize, Op::WindowUnmaximize]
    );
    assert_eq!(
        by_reason(UnsupportedReason::NoPublicWorkspaceApi),
        [
            Op::WorkspaceEnumerate,
            Op::WorkspaceObserve,
            Op::WorkspaceActivate,
            Op::WindowWorkspaceMove,
        ]
    );
}

#[test]
fn each_macos_feature_offers_only_its_own_operations() {
    let base = MacOsFeatures {
        trusted: false,
        observes: false,
        hotkeys: false,
        pick: false,
        pointer: false,
    };
    let base_ops = macos_supported_operations(base);
    for operation in [
        Op::WindowFocusRead,
        Op::OutputEnumerate,
        Op::OutputGeometryRead,
        Op::WindowInspect,
    ] {
        assert!(
            base_ops.contains(operation),
            "{operation:?} is unconditional"
        );
    }
    for operation in [
        Op::PointerRead,
        Op::GlobalHotkeyRegister,
        Op::GlobalHotkeyUnregister,
        Op::WindowPick,
        Op::WindowMove,
        Op::WindowResize,
        Op::WindowFocusRequest,
        Op::WindowMinimize,
        Op::WindowFullscreen,
        Op::OutputObserve,
    ] {
        assert!(
            !base_ops.contains(operation),
            "{operation:?} needs a feature"
        );
    }
    let with = |feature: fn(&mut MacOsFeatures)| {
        let mut features = base;
        feature(&mut features);
        macos_supported_operations(features)
    };
    assert_eq!(
        with(|features| features.pointer = true),
        base_ops.with(Op::PointerRead)
    );
    assert_eq!(
        with(|features| features.hotkeys = true),
        base_ops
            .with(Op::GlobalHotkeyRegister)
            .with(Op::GlobalHotkeyUnregister)
    );
    assert_eq!(
        with(|features| features.observes = true),
        base_ops.with(Op::OutputObserve)
    );
    assert_eq!(
        with(|features| features.trusted = true),
        base_ops
            .with(Op::WindowMove)
            .with(Op::WindowResize)
            .with(Op::WindowFocusRequest)
            .with(Op::WindowMinimize)
            .with(Op::WindowFullscreen)
    );
    assert_eq!(
        with(|features| features.pick = true),
        base_ops,
        "the picker needs trust first"
    );
    assert_eq!(
        with(|features| {
            features.trusted = true;
            features.pick = true;
        }),
        with(|features| features.trusted = true).with(Op::WindowPick)
    );
}

#[test]
fn the_primary_identity_is_the_bundle_id() {
    assert_eq!(
        MACOS_PRIMARY_IDENTITY,
        tessera_core::IdentityField::BundleId
    );
}

#[test]
fn each_x11_gate_degrades_or_removes_only_its_own_operations() {
    let outputs = [
        Op::OutputEnumerate,
        Op::OutputGeometryRead,
        Op::OutputObserve,
    ];
    let operations = OperationSet::from_slice(&[
        Op::WindowEnumerate,
        Op::OutputEnumerate,
        Op::OutputGeometryRead,
        Op::OutputObserve,
        Op::GlobalHotkeyRegister,
        Op::WindowMove,
        Op::WindowResize,
    ]);

    let logical = x11_capability_probe(operations, OutputEnumerationGate::Logical, true, true);
    assert_eq!(logical.operations(), operations);
    assert!(logical.degraded_operations().is_empty());

    let fallback = x11_capability_probe(
        operations,
        OutputEnumerationGate::Fallback(DegradedReason::PhysicalOutputsOnly),
        true,
        true,
    );
    assert_eq!(fallback.operations(), operations);
    assert_eq!(
        fallback.degraded_operations(),
        outputs
            .map(|operation| (operation, DegradedReason::PhysicalOutputsOnly))
            .as_slice()
    );

    let refused = x11_capability_probe(operations, OutputEnumerationGate::Refused, true, true);
    assert_eq!(
        refused.operations(),
        outputs
            .iter()
            .fold(operations, |set, operation| set.without(*operation))
    );
    assert!(refused.degraded_operations().is_empty());

    let hotkeys = x11_capability_probe(operations, OutputEnumerationGate::Logical, false, true);
    assert_eq!(
        hotkeys.degraded_operations(),
        [(
            Op::GlobalHotkeyRegister,
            DegradedReason::ShortcutInventoryUnreadable
        )]
        .as_slice()
    );

    let drags = x11_capability_probe(operations, OutputEnumerationGate::Logical, true, false);
    assert_eq!(
        drags.degraded_operations(),
        [
            (Op::WindowMove, DegradedReason::DragDropPolled),
            (Op::WindowResize, DegradedReason::DragDropPolled),
        ]
        .as_slice()
    );
}
