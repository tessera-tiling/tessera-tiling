// SPDX-License-Identifier: GPL-3.0-or-later
//! 1.5 (WinUI): the provider repeats no value the core decides. The reference trees and the
//! control/rule-editor tree are painted in the live preferences window; what the live UI
//! Automation tree shows is compared by the shared harness with the core's own decision
//! functions. Run explicitly in a Windows desktop session; off Windows there are no cases.
#![cfg(windows)]

mod common;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use common::uia::{close, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::chord::NamedKey;
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, Symbol, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::conformance::{
    AccessibleFacts, ProvidedNode, assert_provider_repeats_no_core_value, contributed_page_tree,
    control_and_rule_form_tree, layout_suggestion_page_tree,
};
use tessera_ui_windows::platform;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationValuePattern, TreeScope_Children,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_HyperlinkControlTypeId,
    UIA_TextControlTypeId, UIA_ValuePatternId,
};

const APPEAR: Duration = Duration::from_secs(30);

/// `automation id -> node` for every painted node.
fn node_map(trees: &[Tree]) -> HashMap<String, &TreeNode> {
    trees
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| (node.id.to_string(), node))
        .collect()
}

/// The ids of nodes with no live peer: everything under a closed fold, which shows none
/// of its body. Mirrors the provider's fold, which renders children only when open.
fn hidden_ids(trees: &[Tree]) -> HashSet<String> {
    fn visit(node: &TreeNode, hidden: bool, out: &mut HashSet<String>) {
        if hidden {
            out.insert(node.id.to_string());
        }
        let hide_children = hidden
            || (node.kind == NodeKind::Fold && !matches!(node.state, NodeState::Checked(true)));
        for child in &node.children {
            visit(child, hide_children, out);
        }
    }
    let mut hidden = HashSet::new();
    for tree in trees {
        visit(tree.root(), false, &mut hidden);
    }
    hidden
}

/// The row body the live element draws: a row whose wrapper holds the card it paints is
/// boxed, a node drawn as a link itself is a link, else plain.
fn body_of(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
) -> windows::core::Result<&'static str> {
    // SAFETY: plain queries over the live UI Automation tree.
    unsafe {
        let children = element.FindAll(TreeScope_Children, &automation.CreateTrueCondition()?)?;
        for index in 0..children.Length()? {
            let child = children.GetElement(index)?;
            if String::from_utf16_lossy(&child.CurrentAutomationId()?).ends_with("#card") {
                return Ok("boxed");
            }
            if child.CurrentControlType()? == UIA_HyperlinkControlTypeId {
                return Ok("link");
            }
        }
    }
    Ok("plain")
}

/// The option a live combo box shows, as an index into the node's options: the one whose text
/// its value reads. A combo box with nothing chosen shows the placeholder, which no option
/// names, so it reads as none.
fn selected_of(
    element: &IUIAutomationElement,
    node: &TreeNode,
) -> windows::core::Result<Option<usize>> {
    if node.kind != NodeKind::Choice {
        return Ok(None);
    }
    // SAFETY: a plain value query over one live element. A Choice with no live value
    // peer (bare note, no box) exposes no Value pattern; report the factory-kept
    // `selected` exactly as the Qt probe does instead of aborting the snapshot.
    let pattern =
        unsafe { element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) };
    let Ok(pattern) = pattern else {
        return Ok(node.selected);
    };
    // SAFETY: `pattern` is a live `IUIAutomationValuePattern` returned by the query above;
    // `CurrentValue` is a plain getter on that interface and only reads the element's value.
    let shown = unsafe { pattern.CurrentValue() };
    let Ok(shown) = shown else {
        return Ok(node.selected);
    };
    let shown = String::from_utf16_lossy(&shown);
    let localizer = Localizer::with_locale("en");
    Ok(node
        .options
        .iter()
        .position(|option| option.text.resolve(&localizer) == shown))
}

/// The text the live element shows. Its name is that text, except where the core names the node
/// apart from what it draws: there the name must be the core's, and the text is the one inside.
fn text_of(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
    node: &TreeNode,
) -> windows::core::Result<String> {
    // SAFETY: plain queries over one live element.
    unsafe {
        let name = String::from_utf16_lossy(&element.CurrentName()?);
        let (Some(spoken), Some(_)) = (&node.accessible_name, &node.text) else {
            return Ok(name);
        };
        let localizer = Localizer::with_locale("en");
        assert_eq!(name, spoken.resolve(&localizer), "name of {}", node.id);
        let texts = automation.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TextControlTypeId.0),
        )?;
        match element.FindFirst(TreeScope_Descendants, &texts) {
            Ok(drawn) => Ok(String::from_utf16_lossy(&drawn.CurrentName()?)),
            Err(_) => Ok(name),
        }
    }
}

/// The provided nodes of the live window; `None` means the UI Automation query did not
/// complete.
fn snapshot(window: HWND, by_id: &HashMap<String, &TreeNode>) -> Option<Vec<ProvidedNode>> {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut nodes = Vec::new();
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let id = String::from_utf16_lossy(&element.CurrentAutomationId()?);
                let Some(node) = by_id.get(id.as_str()) else {
                    continue;
                };
                // A surface painted inline is no dialog, so it has no live default button.
                if matches!(node.kind, NodeKind::Question | NodeKind::Sheet) {
                    continue;
                }
                let last = id.rsplit('/').next().unwrap_or_default();
                nodes.push(ProvidedNode {
                    id: id.clone(),
                    kind: format!("{:?}", node.kind),
                    default_button: None,
                    row_body: body_of(automation, &element)?.to_owned(),
                    key: last.split_once(':').map(|(_, key)| key.to_owned()),
                    selected: selected_of(&element, node)?,
                    text: text_of(automation, &element, node)?,
                });
            }
            Ok(nodes)
        }
    })
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_winui_provider_repeats_no_core_value() {
    let _window = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let mut trees = reference_trees();
    trees.extend(tessera_ui_test_support::conformance::problem_trees());
    trees.push(tessera_ui_test_support::conformance::welcome_window_tree());
    trees.push(control_and_rule_form_tree());
    trees.push(contributed_page_tree());
    trees.push(tessera_ui_test_support::conformance::broken_configuration_tree());
    trees.push(layout_suggestion_page_tree::<
        tessera_ui_windows::WinUiProfile,
    >());
    trees.push(tessera_ui_test_support::conformance::swap_bands_tree());
    let by_id = node_map(&trees);
    let hidden = hidden_ids(&trees);
    // UI Automation omits decorative and layout-only nodes with no accessible name. Every
    // named node must have a live peer; the test must not invent names users would hear.
    // Both Pro status variants share node ids under one content root yet paint both trees,
    // so count every tree occurrence (per-tree), not distinct ids.
    let without_peer = |node: &TreeNode| {
        node.decorative
            || matches!(node.kind, NodeKind::Question | NodeKind::Sheet)
            || node
                .accessible_name
                .as_ref()
                .or(node.text.as_ref())
                .is_none_or(|text| text.resolve(&localizer).is_empty())
    };
    let expected_nodes: Vec<&TreeNode> = trees
        .iter()
        .flat_map(Tree::nodes)
        .filter(|node| !hidden.contains(&node.id.to_string()) && !without_peer(node))
        .collect();
    let expected_len = expected_nodes.len();
    let expected: HashSet<String> = expected_nodes
        .iter()
        .map(|node| node.id.to_string())
        .collect();
    let _owner =
        platform::open_trees(&model, trees.clone()).expect("the WinUI preferences window opens");
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    let mut last = Vec::new();
    let provided = wait_until(APPEAR, || {
        last = snapshot(window, &by_id)?;
        (last.len() == expected_len).then(|| last.clone())
    })
    .unwrap_or_else(|| {
        let live: HashSet<&String> = last.iter().map(|node| &node.id).collect();
        let expected_refs: HashSet<&String> = expected.iter().collect();
        let mut missing: Vec<&&String> = expected_refs.difference(&live).collect();
        missing.sort();
        panic!(
            "every painted node is a live element: {} live of {}, missing {missing:?}",
            last.len(),
            expected_len
        )
    });
    assert_provider_repeats_no_core_value(&trees, &localizer, &provided, &without_peer);
}

/// The live Preferences window of the production adapter, opened on `page`.
fn open_live(page: tessera_ui::SectionId) -> (tessera_ui_windows::Win32RuntimeAdapter, HWND) {
    open_live_sending(page, common::Sent::default(), |_| {})
}

/// [`open_live`], the changes the window submits kept in `sent`.
fn open_live_sending(
    page: tessera_ui::SectionId,
    sent: common::Sent,
    shape: fn(&mut PreferencesModel),
) -> (tessera_ui_windows::Win32RuntimeAdapter, HWND) {
    use std::rc::Rc;
    use tessera_ui::preferences::navigation::preferences_page_action;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::{ActionBus, PreferencesHost};
    let adapter = tessera_ui_windows::Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    shape(&mut model);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(move |change: PreferencesChange| {
            sent.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(page));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    (adapter, window)
}

/// Closes the live window as its close box does and waits until it is gone from the desktop:
/// the WinUI run is process-wide, so the next test opens the window again.
fn destroy_live(open: Option<(tessera_ui_windows::Win32RuntimeAdapter, HWND)>) {
    let Some((adapter, window)) = open else {
        return;
    };
    close(window);
    drop(adapter);
}

/// Adds the screen rectangles of the images under `parent` in the raw view to `out`, outermost
/// first. The layout pictures are decorative, so the control view that `FindAll` reads can leave
/// them out.
fn raw_images(
    walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
    parent: &IUIAutomationElement,
    out: &mut Vec<windows::Win32::Foundation::RECT>,
) -> windows::core::Result<()> {
    use windows::Win32::UI::Accessibility::UIA_ImageControlTypeId;
    // SAFETY: the walker and its elements stay live throughout the traversal.
    unsafe {
        let mut child = walker.GetFirstChildElement(parent);
        while let Ok(element) = child {
            if element.CurrentControlType()? == UIA_ImageControlTypeId
                && !element.CurrentIsOffscreen()?.as_bool()
            {
                out.push(element.CurrentBoundingRectangle()?);
            }
            raw_images(walker, &element, out)?;
            child = walker.GetNextSiblingElement(&element);
        }
    }
    Ok(())
}

/// Screen rectangles of the layout pictures the live window shows. The symbols of the sidebar and
/// of the controls are images too, but smaller than any layout picture: a page that has not drawn
/// its pictures yet answers none.
fn picture_bounds(window: HWND) -> Vec<windows::Win32::Foundation::RECT> {
    with_uia(window, |automation, root| {
        let mut rects = Vec::new();
        // SAFETY: a plain query of the live automation object.
        raw_images(&unsafe { automation.RawViewWalker()? }, root, &mut rects)?;
        rects.retain(|rect| rect.right - rect.left >= 40 && rect.bottom - rect.top >= 20);
        Ok(rects)
    })
    .unwrap_or_default()
}

/// The pixels of the pictures the live window paints, as sRGB bytes.
fn picture_pixels(window: HWND) -> Vec<[u8; 3]> {
    pixels_in(window, &picture_bounds(window))
}

/// The screen rectangle of the Rules page's prominent "new" button in the live window.
fn rules_new_button_bounds(window: HWND) -> Vec<windows::Win32::Foundation::RECT> {
    use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
    bounds_of(
        window,
        UIA_ButtonControlTypeId,
        tessera_i18n::ids::UI_RULES_NEW,
    )
}

/// The screen rectangles of the controls of `kind` the live window shows, found by the text `name`
/// they are spoken with (the production window exposes no node ids).
fn bounds_of(
    window: HWND,
    kind: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
    name: tessera_i18n::Message,
) -> Vec<windows::Win32::Foundation::RECT> {
    let name = Localizer::with_locale("en").text(name);
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut rects = Vec::new();
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()? == kind
                    && String::from_utf16_lossy(&element.CurrentName()?) == name
                    && !element.CurrentIsOffscreen()?.as_bool()
                {
                    let rect = element.CurrentBoundingRectangle()?;
                    if rect.right > rect.left && rect.bottom > rect.top {
                        rects.push(rect);
                    }
                }
            }
            Ok(rects)
        }
    })
    .unwrap_or_default()
}

/// The pixels the live window paints inside `areas`, captured from the window itself
/// (`PrintWindow` with the composed content), as sRGB bytes.
fn pixels_in(window: HWND, areas: &[windows::Win32::Foundation::RECT]) -> Vec<[u8; 3]> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, flags: u32) -> i32;
    }
    let mut out = Vec::new();
    // SAFETY: GDI and window queries target the live window and a bitmap owned here.
    unsafe {
        let mut bounds = RECT::default();
        if GetWindowRect(window, &mut bounds).is_err() {
            return out;
        }
        let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return out;
        };
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        // PW_RENDERFULLCONTENT: the composed WinUI content.
        if PrintWindow(window, dc, 2) != 0 {
            let pixels =
                std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize);
            for picture in areas {
                for y in
                    (picture.top - bounds.top).max(0)..(picture.bottom - bounds.top).min(height)
                {
                    for x in (picture.left - bounds.left).max(0)
                        ..(picture.right - bounds.left).min(width)
                    {
                        let at = ((y * width + x) * 4) as usize;
                        out.push([pixels[at + 2], pixels[at + 1], pixels[at]]);
                    }
                }
            }
        }
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
    }
    out
}

/// The pixel closest to `rgb`, and how far its worst channel is off.
fn nearest(pixels: &[[u8; 3]], rgb: [u8; 3]) -> Option<([u8; 3], u8)> {
    pixels
        .iter()
        .map(|pixel| {
            let off = pixel.iter().zip(rgb).map(|(a, b)| a.abs_diff(b)).max();
            (*pixel, off.unwrap_or(0))
        })
        .min_by_key(|(_, off)| *off)
}

/// The live window's DPI.
fn raw_cycle_dpi(window: HWND) -> u32 {
    // SAFETY: reads the DPI of this process's own live window.
    unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) }
}

/// The cycle rows of the live window: per list item that shows one of `names`, its widest
/// picture in logical pixels and the texts it shows, with the item's screen rectangle and that
/// picture's.
fn cycle_rows(
    window: HWND,
    names: &[String],
) -> Vec<(
    tessera_ui_test_support::conformance::RealizedCycleRow,
    [i32; 4],
    [i32; 4],
)> {
    use windows::Win32::UI::Accessibility::UIA_ListItemControlTypeId;
    // SAFETY: reads the DPI of this process's own live window.
    let scale = f64::from(unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) }) / 96.0;
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = automation.CreateTrueCondition()?;
            let walker = automation.RawViewWalker()?;
            let items = root.FindAll(TreeScope_Descendants, &all)?;
            let mut rows = Vec::new();
            for index in 0..items.Length()? {
                let item = items.GetElement(index)?;
                if item.CurrentControlType()? != UIA_ListItemControlTypeId {
                    continue;
                }
                let inside = item.FindAll(TreeScope_Descendants, &all)?;
                let mut shown = Vec::new();
                for at in 0..inside.Length()? {
                    let element = inside.GetElement(at)?;
                    if element.CurrentControlType()? == UIA_TextControlTypeId {
                        let text = element.CurrentName()?.display().to_string();
                        if !text.is_empty() {
                            shown.push(text);
                        }
                    }
                }
                // The navigation items are list items too; only a cycle row names a layout.
                if !names.iter().any(|name| shown.contains(name)) {
                    continue;
                }
                let mut images = Vec::new();
                raw_images(&walker, &item, &mut images)?;
                if let Some(widest) = images
                    .iter()
                    .max_by_key(|image| image.right - image.left)
                    .map(|image| [image.left, image.top, image.right, image.bottom])
                    .filter(|[left, _, right, _]| right > left)
                {
                    let picture = [
                        f64::from(widest[2] - widest[0]) / scale,
                        f64::from(widest[3] - widest[1]) / scale,
                    ];
                    let place = item.CurrentBoundingRectangle()?;
                    rows.push((
                        tessera_ui_test_support::conformance::RealizedCycleRow { picture, shown },
                        [place.left, place.top, place.right, place.bottom],
                        widest,
                    ));
                }
            }
            Ok(rows)
        }
    })
    .unwrap_or_default()
}

/// The picture the core draws for `layout` in a cycle row at `dpi`, laid over `ground`.
fn core_row_picture(
    model: &PreferencesModel,
    layout: tessera_core::layout::LayoutId,
    dpi: u32,
    ground: [u8; 3],
) -> tessera_ui::thumbnail::Thumbnail {
    use tessera_ui::EnvironmentAppearance as _;
    let dark = tessera_ui_platform_windows::WindowsEnvironmentAppearance::default().color_scheme()
        == tessera_ui::toolkit::names::ColorScheme::Dark;
    let [r, g, b] = tessera_ui_platform_windows::system_raw_accent(dark);
    let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
        .with_accent(tessera_ui::preview::PreviewColor(r, g, b));
    let width = f64::from(model.drawn.layouts.row_thumbnail_width);
    let frame = tessera_ui::preferences::pages::previews::thumbnail_preview(
        &NodeId::root(Surface::Preferences),
        "row",
        layout,
        &model.drawn,
        width,
    )
    .preview
    .expect("a thumbnail is a preview");
    let height = width * frame.aspect;
    let scale = f64::from(dpi) / 96.0;
    let mut picture = frame
        .artwork(
            &drawn,
            dark,
            false,
            width,
            height,
            tessera_ui::preview::artwork::Playback::Still,
        )
        .expect("the core draws the layout")
        .raster(
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        )
        .expect("the picture rasterizes");
    for [r, g, b, a] in picture.rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(*a);
        for (channel, under) in [(r, ground[0]), (g, ground[1]), (b, ground[2])] {
            *channel = ((u16::from(*channel) * alpha + u16::from(under) * (255 - alpha) + 127)
                / 255) as u8;
        }
        *a = 255;
    }
    picture
}

/// Compares what the window paints in `area`, the picture of the cycle row at `place`, with the
/// picture of that row's layout. The bare row and the picture of every other row must differ
/// from the same pixels, so a blank or a wrong picture cannot pass.
fn row_picture_mismatch(
    window: HWND,
    model: &PreferencesModel,
    place: usize,
    area: [i32; 4],
) -> Result<(), String> {
    use tessera_ui::thumbnail::Thumbnail;
    use tessera_ui_test_support::conformance::compare_artwork_pixels;
    use windows::Win32::Foundation::RECT;
    let [left, top, right, bottom] = area;
    let dpi = raw_cycle_dpi(window);
    // The gap between the picture and the name shows the row itself, selected or not.
    let gap =
        tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Windows)
            .layouts
            .row_gap;
    let beside = right + (f64::from(gap) * f64::from(dpi) / 96.0 / 2.0) as i32;
    let middle = (top + bottom) / 2;
    let bare = RECT {
        left: beside,
        top: middle,
        right: beside + 1,
        bottom: middle + 1,
    };
    let ground = *pixels_in(window, &[bare])
        .first()
        .ok_or("the row paints no pixel beside its picture")?;
    let painted = Thumbnail {
        width: (right - left) as usize,
        height: (bottom - top) as usize,
        rgba: pixels_in(
            window,
            &[RECT {
                left,
                top,
                right,
                bottom,
            }],
        )
        .into_iter()
        .flat_map(|[r, g, b]| [r, g, b, 255])
        .collect(),
    };
    let cycle = &model.layouts.active_cycle;
    let expected = core_row_picture(model, cycle[place], dpi, ground);
    compare_artwork_pixels(&painted, &expected)?;
    let mut blank = expected;
    for pixel in blank.rgba.as_chunks_mut::<4>().0 {
        *pixel = [ground[0], ground[1], ground[2], 255];
    }
    if compare_artwork_pixels(&painted, &blank).is_ok() {
        return Err("the picture cannot be told from the bare row".to_owned());
    }
    for (other, layout) in cycle.iter().enumerate().filter(|(at, _)| *at != place) {
        if compare_artwork_pixels(&painted, &core_row_picture(model, *layout, dpi, ground)).is_ok()
        {
            return Err(format!(
                "the picture also matches the layout of row {other}"
            ));
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_cycle_rows_draw_the_core_picture_box_and_no_number() {
    let _window = common::uia::live_window();
    fn shape(model: &mut PreferencesModel) {
        let ids: Vec<_> = model
            .layouts
            .available()
            .iter()
            .map(|entry| entry.id)
            .collect();
        model.layouts.active_cycle = ids[..3].to_vec();
        model.selected_layout = ids[1];
    }
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    shape(&mut model);
    let names: Vec<String> = model
        .layouts
        .active_cycle
        .iter()
        .map(|id| localizer.text(tessera_ui::preferences::layout_message(*id)))
        .collect();
    let open = open_live_sending(
        tessera_ui::SectionId::Layouts,
        common::Sent::default(),
        shape,
    );
    // The rows can still be moving into place when the list first shows; measure them once
    // two probes agree on every row's place and picture.
    let mut last = Vec::new();
    let rows = wait_until(APPEAR, || {
        let rows = cycle_rows(open.1, &names);
        let drawn: Vec<_> = rows
            .iter()
            .map(|(row, place, _)| (row.picture, *place))
            .collect();
        let settled = rows.len() == 3 && drawn == last;
        last = drawn;
        settled.then(|| {
            // A width that misses the core box shows here whether the DPI, the picture or its
            // row is off.
            eprintln!(
                "cycle-row raw: dpi {:?}, rows {:?}",
                raw_cycle_dpi(open.1),
                rows.iter()
                    .map(|(row, place, widest)| (row.picture, *place, *widest))
                    .collect::<Vec<_>>()
            );
            rows.into_iter()
                .map(|(row, _, widest)| (row, widest))
                .collect::<Vec<_>>()
        })
    })
    .unwrap_or_else(|| {
        panic!(
            "the three cycle rows and their pictures do not settle: rows with a picture {last:?}, \
             pictures of the window {:?}, elements {}",
            picture_bounds(open.1),
            common::uia::tree_dump(open.1)
        )
    });
    let order: Vec<_> = rows
        .iter()
        .filter_map(|(row, _)| names.iter().find(|name| row.shown.contains(name)))
        .collect();
    tessera_ui_test_support::assert_eq!(
        order,
        names.iter().collect::<Vec<_>>(),
        "the rows stand in cycle order"
    );
    // A picture has its size before its frame is shown: wait for the paint, not the layout.
    let mut mismatch = None;
    let painted = wait_until(APPEAR, || {
        mismatch = rows.iter().enumerate().find_map(|(place, (_, area))| {
            row_picture_mismatch(open.1, &model, place, *area)
                .err()
                .map(|error| format!("row {place}: {error}"))
        });
        mismatch.is_none().then_some(())
    });
    assert!(
        painted.is_some(),
        "every row paints the picture of its layout: {mismatch:?}"
    );
    destroy_live(Some(open));
    let rows: Vec<_> = rows.into_iter().map(|(row, _)| row).collect();
    tessera_ui_test_support::conformance::assert_cycle_rows_conform(&model, &rows);
}

/// The live Layouts page under a platform appearance the test controls.
struct LiveAccent {
    open: std::cell::RefCell<Option<(tessera_ui_windows::Win32RuntimeAdapter, HWND)>>,
    accents: std::cell::RefCell<Vec<([u8; 3], [u8; 3])>>,
}

impl LiveAccent {
    fn assert_next_panel_and_card(&self, preferences: HWND) {
        use tessera_ui::hud::{Hud, HudNotice, spoken_text};
        use tessera_ui::{HudHost, HudSurface};
        use tessera_ui_test_support::conformance::guide::fixture;
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
        use windows::core::PCWSTR;

        let raw = tessera_ui::accent::raw_accent_in_force(true).expect("reported colour");
        let paints = |title: &str, expected: [u8; 3]| {
            let wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
            let mut closest = None;
            wait_until(Duration::from_secs(10), || {
                let mut area = RECT::default();
                // SAFETY: the title buffer and the out parameter live through these synchronous queries.
                let window = unsafe {
                    let window = FindWindowW(None, PCWSTR(wide.as_ptr())).ok()?;
                    GetWindowRect(window, &mut area).ok()?;
                    window
                };
                closest = Some((area, nearest(&pixels_in(window, &[area]), expected)));
                closest?.1.filter(|(_, off)| *off <= 2).map(|_| ())
            })
            .ok_or(closest)
        };
        let runtime = tessera_ui_windows::WinUiRuntimeAdapter::new();
        let mut guide = runtime.create_panel().expect("shortcuts panel");
        let mut panel = fixture("dark");
        assert_eq!(guide.accent(), Some(raw));
        panel.paint_with(raw);
        // The core lightens a fill that is too dark for the ground of the panel.
        let face = panel.fill;
        let area = common::work_area::primary_work_area();
        guide.place_within(area);
        guide.show(&panel);
        let panel_paints = paints(&panel.title, face);
        guide.close();
        assert!(
            panel_paints.is_ok(),
            "the next shortcuts panel must paint {face:?}: {panel_paints:?}"
        );

        let en = std::sync::Arc::new(Localizer::with_locale("en"));
        let notice = Hud::tree(&HudNotice::layout_card(
            tessera_core::layout::LayoutId::Tall,
            None,
            None,
            &en,
        ));
        let hud = live_hud(&en);
        hud.place_within(area);
        hud.show(&notice);
        let face = tessera_ui::accent::layout_card_fill(raw);
        let card_paints = paints(&spoken_text(&notice, &en), face);
        hud.destroy();
        assert!(
            card_paints.is_ok(),
            "the next layout card must paint {face:?}: {card_paints:?}"
        );
        common::uia::bring_to_foreground(preferences);
    }
}

impl tessera_ui_test_support::conformance::RealizedAccent for LiveAccent {
    fn open(&mut self) {
        let (adapter, window) = open_live(tessera_ui::SectionId::Layouts);
        wait_until(APPEAR, || {
            (!picture_bounds(window).is_empty()).then_some(())
        })
        .expect("the Layouts page shows its pictures");
        self.open.replace(Some((adapter, window)));
    }

    fn settle(&mut self) {
        let Some(window) = self.open.borrow().as_ref().map(|(_, window)| *window) else {
            return;
        };
        // The repaint lands on the WinUI thread: wait until three captures in a row agree.
        let mut last = Vec::new();
        let mut agreeing = 0;
        let still = wait_until(Duration::from_secs(10), || {
            let now = picture_pixels(window);
            agreeing = if !now.is_empty() && now == last {
                agreeing + 1
            } else {
                0
            };
            last = now;
            (agreeing >= 2).then_some(())
        });
        if still.is_none() {
            eprintln!(
                "accent: the pictures did not hold still, {} pixels",
                last.len()
            );
        }
        self.assert_next_panel_and_card(window);
    }

    fn dark(&self) -> bool {
        use tessera_ui::EnvironmentAppearance as _;
        tessera_ui_platform_windows::WindowsEnvironmentAppearance::default().color_scheme()
            == tessera_ui::toolkit::names::ColorScheme::Dark
    }

    /// Reads the button's labelled fill and returns to the previews without closing Preferences.
    fn part_accent(&self, part: tessera_ui::accent::AccentPart) -> Option<[u8; 3]> {
        if part != tessera_ui::accent::AccentPart::PrimaryButton {
            return None;
        }
        let raw = tessera_ui::accent::raw_accent_in_force(self.dark())?;
        let accent = tessera_ui::accent::accent_fill(raw).0;
        use tessera_ui::ActionBus as _;
        use tessera_ui::preferences::navigation::preferences_page_action;
        let open = self.open.borrow();
        let (adapter, window) = open.as_ref()?;
        let window = *window;
        adapter.activate_action(&preferences_page_action(tessera_ui::SectionId::Rules));
        let buttons = wait_until(APPEAR, || {
            let buttons = rules_new_button_bounds(window);
            (!buttons.is_empty()).then_some(buttons)
        })?;
        let mut closest = None;
        let painted = wait_until(Duration::from_secs(10), || {
            closest = nearest(&pixels_in(window, &buttons), accent);
            closest.filter(|(_, off)| *off <= 1).map(|_| accent)
        });
        eprintln!("accent: button {buttons:?} needs {accent:?}, closest {closest:?}");
        adapter.activate_action(&preferences_page_action(tessera_ui::SectionId::Layouts));
        painted
    }

    fn preview_paints(&self, rgb: [u8; 3]) -> bool {
        let Some(window) = self.open.borrow().as_ref().map(|(_, window)| *window) else {
            return false;
        };
        use tessera_ui::preview::{PreviewColor, artwork::Playback};
        use tessera_ui::toolkit::drawn::DrawnValues;
        let current =
            tessera_ui::accent::raw_accent_in_force(self.dark()).expect("accent in force");
        let mut accents = self.accents.borrow_mut();
        if tessera_ui::accent::accent_fill(current).0 == rgb
            && !accents.iter().any(|(key, _)| *key == rgb)
        {
            accents.push((rgb, current));
        }
        let Some(raw) = accents
            .iter()
            .find_map(|(key, value)| (*key == rgb).then_some(*value))
        else {
            eprintln!("accent: no raw accent is known for {rgb:?}, in force {current:?}");
            return false;
        };
        drop(accents);
        let drawn = DrawnValues::for_design(tessera_ui::Design::Windows)
            .with_accent(PreviewColor(raw[0], raw[1], raw[2]));
        let pictures = picture_bounds(window);
        eprintln!(
            "accent: looking for {rgb:?} from {raw:?}, dark {}, in {} pictures",
            self.dark(),
            pictures.len()
        );
        pictures.into_iter().any(|rect| {
            let width = (rect.right - rect.left) as u32;
            let height = (rect.bottom - rect.top) as u32;
            let node = tessera_ui::preferences::pages::previews::thumbnail_preview(
                &NodeId::root(Surface::Preferences),
                "tall",
                tessera_core::layout::LayoutId::Tall,
                &drawn,
                f64::from(width),
            );
            let Some(preview) = node.preview else {
                return false;
            };
            let (w, h) = tessera_ui::preview::extent(&preview, &drawn);
            let Some(expected) = preview
                .artwork(&drawn, self.dark(), false, w, h, Playback::Still)
                .and_then(|frame| frame.raster(width, height))
            else {
                return false;
            };
            let Some(plan) = tessera_ui::preferences::pages::previews::picture_plan_settled(
                &preview, &drawn, w, h,
            ) else {
                return false;
            };
            let Some(main) = plan
                .windows
                .iter()
                .find(|part| part.fill == tessera_ui::preview::PaletteRole::AccentFill)
            else {
                return false;
            };
            let body = main.body.rect;
            let pixels = pixels_in(window, &[rect]);
            let samples = [0.35, 0.5, 0.65].map(|part| {
                let x = ((plan.fit.left + (body.x + body.width * part) * plan.fit.scale) / w
                    * f64::from(width)) as usize;
                let y = ((plan.fit.top + (body.y + body.height * 0.5) * plan.fit.scale) / h
                    * f64::from(height)) as usize;
                let at = y * width as usize + x;
                (
                    pixels.get(at).copied(),
                    expected.rgba.as_chunks::<4>().0.get(at).copied(),
                )
            });
            eprintln!("accent: picture {rect:?}, painted and wanted {samples:?}");
            samples.into_iter().all(|sample| {
                matches!(sample, (Some(actual), Some([r, g, b, 255]))
                    if actual.iter().zip([r, g, b]).all(|(a, b)| a.abs_diff(b) <= 3))
            })
        })
    }

    fn close(&mut self) {
        destroy_live(self.open.take());
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn a_system_accent_change_repaints_the_open_previews() {
    let _window = common::uia::live_window();
    use tessera_ui_test_support::adapters::FakeSystemAppearance;
    let source = FakeSystemAppearance::watching(Some([0xc4, 0x2b, 0x1c]));
    tessera_ui_test_support::conformance::assert_accent_refresh_conforms::<
        tessera_ui_windows::WinUiProfile,
    >(
        &mut LiveAccent {
            open: std::cell::RefCell::new(None),
            accents: std::cell::RefCell::new(Vec::new()),
        },
        source,
    );
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_open_rules_button_repaints_its_fill_and_caption_together() {
    use tessera_ui::accent::accent_fill;
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::plugin::{notify_accent, notify_scheme};

    let _exclusive = common::uia::live_window();
    let open = open_live(tessera_ui::SectionId::Rules);
    let result = std::panic::catch_unwind(|| {
        let window = open.1;
        for scheme in [SchemeChoice::Light, SchemeChoice::Dark] {
            notify_scheme(scheme);
            for accent in [[0x35, 0x84, 0xe4], [0xaf, 0xff, 0x00]] {
                notify_accent(Some(accent));
                let (fill, ink) = accent_fill(accent);
                let actual = wait_until(APPEAR, || {
                    let pixels = pixels_in(window, &rules_new_button_bounds(window));
                    let contains = |rgb: [u8; 3]| {
                        pixels.iter().any(|pixel| {
                            pixel
                                .iter()
                                .zip(rgb)
                                .all(|(channel, expected)| channel.abs_diff(expected) <= 2)
                        })
                    };
                    (contains(fill) && contains(ink)).then_some(())
                });
                assert!(
                    actual.is_some(),
                    "{scheme:?}: live button did not paint both {fill:?} and {ink:?}"
                );
            }
        }
    });
    notify_accent(None);
    notify_scheme(SchemeChoice::System);
    destroy_live(Some(open));
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_row_that_adds_a_layout_takes_the_chosen_accent() {
    use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
    assert_text_takes_the_chosen_accent(
        "the_row_that_adds_a_layout_takes_the_chosen_accent",
        tessera_ui::SectionId::Layouts,
        UIA_ButtonControlTypeId,
        tessera_i18n::ids::UI_LAYOUTS_ADD_LAYOUT,
    );
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn a_link_takes_the_chosen_accent() {
    assert_text_takes_the_chosen_accent(
        "a_link_takes_the_chosen_accent",
        tessera_ui::SectionId::Mouse,
        UIA_HyperlinkControlTypeId,
        tessera_i18n::ids::UI_MOUSE_SHORTCUTS_LINK,
    );
}

/// The hue of `pixel` as a direction, and how strong it is: zero for a grey. A thin stroke mixes
/// the ink with the grey ground, which weakens the hue and does not turn it.
fn hue([r, g, b]: [u8; 3]) -> ([f64; 3], f64) {
    let channels = [r, g, b].map(f64::from);
    let mean = channels.iter().sum::<f64>() / 3.0;
    let tint = channels.map(|channel| channel - mean);
    let strength = tint.iter().map(|part| part * part).sum::<f64>().sqrt();
    (tint.map(|part| part / strength.max(1.0)), strength)
}

/// How near the hues of two colours are: 1 for the same hue, -1 for the opposite one.
fn hue_match(a: [u8; 3], b: [u8; 3]) -> f64 {
    hue(a).0.iter().zip(hue(b).0).map(|(a, b)| a * b).sum()
}

/// Scrolls the control of `kind` named `name` into view, as the keyboard focus does.
fn bring_into_view(
    window: HWND,
    kind: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
    name: tessera_i18n::Message,
) {
    let name = Localizer::with_locale("en").text(name);
    wait_until(APPEAR, || {
        with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let condition = automation.CreateAndCondition(
                    &common::uia::named_condition(automation, &name)?,
                    &automation.CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(kind.0),
                    )?,
                )?;
                let element = root.FindFirst(TreeScope_Descendants, &condition)?;
                let _ = element.SetFocus();
                Ok(())
            }
        })
    })
    .unwrap_or_else(|| panic!("the window has no control named {name}"));
}

/// The text of the control has the hue of the chosen accent in both schemes, and loses it when the
/// person goes back to the accent of the system. `test` is the case that asks.
fn assert_text_takes_the_chosen_accent(
    test: &str,
    page: tessera_ui::SectionId,
    kind: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
    name: tessera_i18n::Message,
) {
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::plugin::{notify_accent, notify_scheme};
    use tessera_ui_test_support::test_support::test_env::exit_unrun;

    /// Orange and blue, opposite hues.
    const CHOICES: [[u8; 3]; 2] = [[0xc2, 0x41, 0x0f], [0x1e, 0x5a, 0xd2]];
    /// The weakest hue that counts as ink: the ground has a trace of one.
    const FAINT: f64 = 16.0;

    let Some(system) = tessera_ui_platform_windows::accent_shade(0) else {
        exit_unrun(
            test,
            "the accent of Windows",
            "Windows does not give its accent",
        );
    };
    let [first, second] = CHOICES;
    let chosen = if hue_match(first, system) <= hue_match(second, system) {
        first
    } else {
        second
    };

    let _exclusive = common::uia::live_window();
    let open = open_live(page);
    let result = std::panic::catch_unwind(|| {
        let window = open.1;
        for (scheme, dark) in [(SchemeChoice::Light, false), (SchemeChoice::Dark, true)] {
            notify_scheme(scheme);
            for (accent, takes) in [(Some(chosen), true), (None, false)] {
                notify_accent(accent);
                bring_into_view(window, kind, name);
                let (mut strongest, mut on_dark) = (None, false);
                let settled = wait_until(APPEAR, || {
                    let pixels = pixels_in(window, &bounds_of(window, kind, name));
                    // Most pixels are ground: they tell when the window shows the scheme.
                    let deep = pixels.iter().filter(|pixel| pixel[1] < 128).count();
                    on_dark = 2 * deep > pixels.len();
                    strongest = pixels
                        .into_iter()
                        .max_by(|a, b| hue(*a).1.total_cmp(&hue(*b).1));
                    let ink = strongest?;
                    let has =
                        hue(ink).1 >= FAINT && hue_match(ink, chosen) > hue_match(ink, system);
                    (on_dark == dark && has == takes).then_some(())
                });
                if strongest.is_none() {
                    exit_unrun(
                        test,
                        "the control on the screen",
                        "no pixel of the control shows, also after it took the focus",
                    );
                }
                let verb = if takes { "does not have" } else { "keeps" };
                assert!(
                    settled.is_some(),
                    "{scheme:?}: the text {verb} the chosen accent {chosen:?}: its strongest pixel is \
                     {strongest:?} (dark ground: {on_dark}), the accent of Windows {system:?}"
                );
            }
        }
    });
    notify_accent(None);
    notify_scheme(SchemeChoice::System);
    destroy_live(Some(open));
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

#[test]
#[ignore = "needs a Windows desktop session"]
fn the_rules_button_keeps_the_pair_while_hovered_and_pressed_in_light() {
    assert_pointer_contrast(tessera_ui::color_scheme::SchemeChoice::Light);
}

#[test]
#[ignore = "needs a Windows desktop session"]
fn the_rules_button_keeps_the_pair_while_hovered_and_pressed_in_dark() {
    assert_pointer_contrast(tessera_ui::color_scheme::SchemeChoice::Dark);
}

fn assert_pointer_contrast(scheme: tessera_ui::color_scheme::SchemeChoice) {
    use tessera_ui::plugin::{notify_accent, notify_scheme};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEINPUT, SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

    fn send_mouse(flags: MOUSE_EVENT_FLAGS) -> bool {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        // SAFETY: a single correctly sized input record on the dedicated desktop.
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
    }
    struct RestorePointer {
        original: POINT,
        outside: POINT,
        pressed: bool,
    }
    impl Drop for RestorePointer {
        fn drop(&mut self) {
            if self.pressed {
                // SAFETY: this test owns the dedicated pointer and the target window.
                let _ = unsafe { SetCursorPos(self.outside.x, self.outside.y) };
                let _ = send_mouse(MOUSEEVENTF_LEFTUP);
            }
            // SAFETY: restores the position read before the test moved it.
            let _ = unsafe { SetCursorPos(self.original.x, self.original.y) };
        }
    }

    let _exclusive = common::uia::live_window();
    let _scheme = platform::notice_test_scheme(scheme);
    let open = open_live(tessera_ui::SectionId::Rules);
    let result = std::panic::catch_unwind(|| {
        let window = open.1;
        notify_scheme(scheme);
        let accent = [0xaf, 0xff, 0x00];
        notify_accent(Some(accent));
        let (fill, ink) = tessera_ui::accent::accent_fill(accent);
        let area = wait_until(APPEAR, || {
            rules_new_button_bounds(window).into_iter().next()
        })
        .expect("Rules button bounds");
        let pair = || {
            let pixels = pixels_in(window, &[area]);
            [fill, ink].map(|rgb| {
                pixels
                    .iter()
                    .any(|pixel| pixel.iter().zip(rgb).all(|(a, b)| a.abs_diff(b) <= 2))
            })
        };
        assert!(
            wait_until(APPEAR, || (pair() == [true; 2]).then_some(())).is_some(),
            "the resting button must paint the contrast pair"
        );
        let mut cursor = POINT::default();
        // SAFETY: the point is writable and this test owns the desktop session.
        unsafe { GetCursorPos(&raw mut cursor) }.expect("pointer position");
        let y = (area.top + area.bottom) / 2;
        let mut restore = RestorePointer {
            original: cursor,
            outside: POINT {
                x: area.left - 8,
                y,
            },
            pressed: false,
        };
        // SAFETY: coordinates point inside the test window's button.
        unsafe { SetCursorPos((area.left + area.right) / 2, y) }.expect("hover Rules button");
        // SAFETY: waits for a compositor frame after the pointer move.
        unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.expect("flush hover frame");
        assert_eq!(
            pair(),
            [true; 2],
            "the hovered button must paint the contrast pair"
        );
        assert!(send_mouse(MOUSEEVENTF_LEFTDOWN));
        restore.pressed = true;
        // SAFETY: waits for a compositor frame after the pointer press.
        unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.expect("flush pressed frame");
        assert_eq!(
            pair(),
            [true; 2],
            "the pressed button must paint the contrast pair"
        );
        // SAFETY: leave the test button before releasing it to avoid triggering the action.
        unsafe { SetCursorPos(area.left - 8, y) }.expect("leave Rules button");
        // SAFETY: waits for a compositor frame after leaving the button.
        unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.expect("flush pointer exit");
        assert!(send_mouse(MOUSEEVENTF_LEFTUP));
        restore.pressed = false;
    });
    notify_accent(None);
    notify_scheme(tessera_ui::color_scheme::SchemeChoice::System);
    destroy_live(Some(open));
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

/// Where the keyboard focus is: the element UI Automation reports (class, name, automation id)
/// and the foreground and focused windows.
fn focus_report(window: HWND) -> String {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo,
    };
    let element = with_uia(window, |automation, _| {
        // SAFETY: reads the live focus element.
        unsafe {
            let focused = automation.GetFocusedElement()?;
            Ok(format!(
                "{:?} {:?} {:?} pid {}",
                focused.CurrentClassName()?.display().to_string(),
                focused.CurrentName()?.display().to_string(),
                focused.CurrentAutomationId()?.display().to_string(),
                focused.CurrentProcessId()?
            ))
        }
    });
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain window queries into a sized local struct.
    let (foreground, focus, gui) = unsafe {
        let gui = GetGUIThreadInfo(0, &raw mut info).is_ok();
        (GetForegroundWindow(), GetFocus(), gui)
    };
    format!(
        "element {element:?}, window {window:?}, foreground {foreground:?}, focus of this thread {focus:?}, foreground thread focus {:?} ({gui}), windows {:?}",
        info.hwndFocus,
        common::uia::process_windows()
    )
}

/// The live window of the production adapter, read through UI Automation and driven with
/// native key presses (`SendInput`).
struct LiveKeyboard {
    open: Option<(tessera_ui_windows::Win32RuntimeAdapter, HWND)>,
    /// Where the open question returns the focus.
    returning: Option<NodeId>,
}

impl LiveKeyboard {
    fn window(&self) -> Option<HWND> {
        self.open.as_ref().map(|(_, window)| *window)
    }

    /// The element UI Automation reports as focused, by automation id, when it is in the window.
    fn focused_id(&self) -> Option<String> {
        let window = self.window()?;
        with_uia(window, |automation, _| {
            // SAFETY: reads the live focus element.
            unsafe {
                Ok(automation
                    .GetFocusedElement()?
                    .CurrentAutomationId()?
                    .display()
                    .to_string())
            }
        })
    }
}

/// WinUI's class name sometimes already includes its namespace. The profile names it once.
fn winui_role(class: &str) -> &'static str {
    use tessera_ui::toolkit::component::NodeKind;
    match class.rsplit('.').next().unwrap_or(class) {
        "NavigationViewItem" => tessera_ui_windows::WinUiProfile::control(NodeKind::NavItem),
        "NavigationView" => tessera_ui_windows::WinUiProfile::control(NodeKind::Sidebar),
        "Button" => tessera_ui_windows::WinUiProfile::control(NodeKind::Button),
        "ToggleSwitch" => tessera_ui_windows::WinUiProfile::control(NodeKind::Switch),
        "TextBox" => tessera_ui_windows::WinUiProfile::control(NodeKind::Entry),
        "ComboBox" => tessera_ui_windows::WinUiProfile::control(NodeKind::Choice),
        "RadioButton" => tessera_ui_windows::WinUiProfile::control(NodeKind::Radio),
        "NumberBox" => tessera_ui_windows::WinUiProfile::control(NodeKind::Number),
        "AutoSuggestBox" => tessera_ui_windows::WinUiProfile::control(NodeKind::Search),
        "CheckBox" => "Microsoft.UI.Xaml.Controls.CheckBox",
        "SettingsCard" => "CommunityToolkit.WinUI.Controls.SettingsCard",
        _ => "unmapped-winui-role",
    }
}

impl tessera_ui_test_support::conformance::NativeKeyboard for LiveKeyboard {
    type Role = &'static str;

    fn open(&mut self) {
        let (adapter, window) =
            open_live(tessera_ui::preferences::pages::shell_state::OPENING_PAGE);
        assert!(
            common::uia::bring_to_foreground(window),
            "the window comes to the foreground; the focus is on {}",
            focus_report(window)
        );
        self.open = Some((adapter, window));
        wait_until(APPEAR, || self.focused_id().filter(|id| !id.is_empty())).unwrap_or_else(|| {
            panic!(
                "the window takes the keyboard focus; the focus is on {}",
                focus_report(window)
            )
        });
    }

    fn visible(&self) -> bool {
        // SAFETY: a plain query of this process's window.
        self.window().is_some_and(|window| unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(window).as_bool()
        })
    }

    fn focused(&self) -> Option<NodeId> {
        let id = self.focused_id().filter(|id| !id.is_empty())?;
        Some(
            tessera_ui::SectionId::all()
                .iter()
                .map(|section| tessera_ui::preferences::pages::shell::nav_item_id(*section))
                .find(|row| row.to_string() == id)
                // Focus on anything else is no row the core names.
                .unwrap_or_else(|| NodeId::root(Surface::Preferences).child("unnamed-focus")),
        )
    }

    fn question_open(&self) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    if all.GetElement(index)?.CurrentAutomationId()? == "PrimaryButton" {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        })
        .unwrap_or(false)
    }

    fn ask(&mut self, request: DialogRequest, focus_return: Option<NodeId>) {
        platform::ask_from(request, focus_return.clone());
        // The dialog takes the focus once it is shown.
        wait_until(APPEAR, || {
            (self.question_open() && self.focused() != focus_return).then_some(())
        });
        self.returning = focus_return;
    }

    fn press(&mut self, key: NamedKey) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_ESCAPE,
            VK_RETURN,
        };
        let vk = match key {
            NamedKey::Escape => VK_ESCAPE,
            NamedKey::Return => VK_RETURN,
            other => panic!("the keyboard suite presses no {other:?}"),
        };
        if let Some(window) = self.window() {
            assert!(
                common::uia::bring_to_foreground(window),
                "the window is in front for the key press; the focus is on {}",
                focus_report(window)
            );
        }
        let event = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let events = [event(Default::default()), event(KEYEVENTF_KEYUP)];
        // SAFETY: two initialized keyboard inputs with the declared ABI size.
        let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        assert_eq!(sent, 2, "the key press is delivered");
        // The window handles it on its own thread: wait until the question is gone and the
        // focus is back where it returns.
        let returning = self.returning.take();
        wait_until(Duration::from_secs(5), || {
            (!self.question_open() && (returning.is_none() || self.focused() == returning))
                .then_some(())
        });
    }

    fn accessible(&self, id: &NodeId) -> Option<AccessibleFacts<&'static str>> {
        let window = self.window()?;
        let wanted = id.to_string();
        with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentAutomationId()? == wanted.as_str() {
                        let class = element.CurrentClassName()?.display().to_string();
                        return Ok(Some(AccessibleFacts {
                            role: winui_role(&class),
                            name: element.CurrentName()?.display().to_string(),
                            enabled: element.CurrentIsEnabled()?.as_bool(),
                        }));
                    }
                }
                Ok(None)
            }
        })
        .flatten()
    }

    fn close(&mut self) {
        destroy_live(self.open.take());
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_live_window_keeps_the_core_keyboard_behavior() {
    let _window = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    tessera_ui_test_support::conformance::assert_keyboard_conforms::<
        tessera_ui_windows::WinUiProfile,
        _,
    >(
        &mut LiveKeyboard {
            open: None,
            returning: None,
        },
        &localizer,
    );
}

/// The visible window of this process whose title is `title`.
fn window_titled(title: &str) -> Option<HWND> {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;
    struct Search<'a> {
        title: &'a str,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` carries the `Search` of `window_titled`, alive through the call.
        let search = unsafe { &mut *(param.0 as *mut Search<'_>) };
        // SAFETY: plain queries about the window being enumerated.
        let matches = unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut process));
            let mut text = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut text).max(0) as usize;
            process == GetCurrentProcessId()
                && IsWindowVisible(hwnd).as_bool()
                && String::from_utf16_lossy(&text[..len]) == search.title
        };
        if matches {
            search.found = Some(hwnd);
            BOOL(0)
        } else {
            BOOL(1)
        }
    }
    let mut search = Search { title, found: None };
    // SAFETY: `visit` only touches the `Search` behind `lparam`.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) };
    search.found
}

/// The opacity the desktop composes `window` with: its layered alpha, full when it is not
/// layered.
fn window_opacity(window: HWND) -> f64 {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindowLongPtrW,
        LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, WS_EX_LAYERED,
    };
    // SAFETY: plain queries of a window of this process.
    unsafe {
        if GetWindowLongPtrW(window, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize == 0 {
            return 1.0;
        }
        let mut alpha = 0u8;
        let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
        if GetLayeredWindowAttributes(window, None, Some(&raw mut alpha), Some(&raw mut flags))
            .is_err()
            || flags.0 & LWA_ALPHA.0 == 0
        {
            return 1.0;
        }
        f64::from(alpha) / 255.0
    }
}

/// The production HUD surface, placed on the primary work area, its card held a minute.
fn live_hud(localizer: &std::sync::Arc<Localizer>) -> tessera_ui_platform_windows::Win32HudSurface {
    use tessera_ui::HudSurface as _;
    tessera_ui_platform_windows::hud::show_badges_to_readers();
    let surface = tessera_ui_platform_windows::Win32HudSurface::with_errors(
        Duration::from_secs(60),
        tessera_ui_platform_windows::ErrorLog::default(),
        std::sync::Arc::clone(localizer),
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    surface.place_within(common::work_area::primary_work_area());
    surface
}

/// The live HUD window, read through UI Automation.
struct LiveHud {
    surface: tessera_ui_platform_windows::Win32HudSurface,
    localizer: std::sync::Arc<Localizer>,
    window: Option<HWND>,
}

impl LiveHud {
    fn texts(&self) -> Vec<String> {
        use windows::Win32::UI::Accessibility::UIA_TextControlTypeId;
        let Some(window) = self.window else {
            return Vec::new();
        };
        with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut texts = Vec::new();
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_TextControlTypeId {
                        texts.push(element.CurrentName()?.display().to_string());
                    }
                }
                Ok(texts)
            }
        })
        .unwrap_or_default()
    }
}

/// The window of the badge: its title is one invisible mark.
fn badge_window() -> windows::Win32::Foundation::HWND {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::{PCWSTR, w};
    // SAFETY: a plain query by title.
    unsafe { FindWindowW(PCWSTR::null(), w!("\u{2060}")) }.expect("the badge is shown")
}

impl tessera_ui_test_support::conformance::RealizedHud for LiveHud {
    fn show(&mut self, tree: &Tree) {
        use tessera_ui::HudSurface as _;
        self.surface.show(tree);
        let title = tessera_ui::hud::spoken_text(tree, &self.localizer);
        self.window = wait_until(APPEAR, || window_titled(&title));
        // The card's texts land on the WinUI thread after the window: wait until two reads in a
        // row agree.
        let mut last = Vec::new();
        let _ = wait_until(APPEAR, || {
            let now = self.texts();
            let settled = !now.is_empty() && now == last;
            last = now;
            settled.then_some(())
        });
    }

    fn drawn_texts(&self) -> Vec<String> {
        self.texts()
    }

    fn accessible_text(&self) -> String {
        let Some(window) = self.window else {
            return String::new();
        };
        with_uia(window, |_, root| {
            // SAFETY: a plain read of the window element's name.
            unsafe { Ok(root.CurrentName()?.display().to_string()) }
        })
        .unwrap_or_default()
    }

    /// UI Automation does not show the border of the card, so the card is taken as the window less
    /// the room above it. The window, the badge and the content are read back.
    fn drawn_badge(&self) -> tessera_ui_test_support::conformance::hud::DrawnBadge {
        use tessera_core::geometry::Rect;
        use windows::Win32::UI::Accessibility::{UIA_ButtonControlTypeId, UIA_TextControlTypeId};
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        let window = self.window.expect("the card is shown");
        // SAFETY: a plain query of a live window.
        let dpi = unsafe { GetDpiForWindow(window) };
        let logical = |device: i32| {
            let length = tessera_ui_platform_windows::util::to_logical(device.unsigned_abs(), dpi);
            device.signum() * length as i32
        };
        let (frame, content) = with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut content = Vec::new();
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    let id = String::from_utf16_lossy(&element.CurrentAutomationId()?);
                    let kind = element.CurrentControlType()?;
                    let at = element.CurrentBoundingRectangle()?;
                    if kind == UIA_TextControlTypeId
                        || kind == UIA_ButtonControlTypeId
                        || ["Layout", "Warning", "Failure"].contains(&id.as_str())
                    {
                        content.push(at.top);
                    }
                }
                Ok((root.CurrentBoundingRectangle()?, content))
            }
        })
        .expect("the live card");
        let badge = with_uia(badge_window(), |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut badge = None;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentAutomationId()? == "BrandMark" {
                        badge = Some(element.CurrentBoundingRectangle()?);
                    }
                }
                Ok(badge)
            }
        })
        .expect("the live badge")
        .expect("one badge");
        let rect = |at: windows::Win32::Foundation::RECT| {
            Rect::new(
                logical(at.left - frame.left),
                logical(at.top - frame.top),
                logical(at.right - at.left).unsigned_abs(),
                logical(at.bottom - at.top).unsigned_abs(),
            )
            .expect("a rectangle")
        };
        // The badge has a window of its own above the card's: what is drawn is both.
        let (card, badge) = (rect(frame), rect(badge));
        let top = card.y().min(badge.y());
        let height = card.height() + (card.y() - top).unsigned_abs();
        tessera_ui_test_support::conformance::hud::DrawnBadge {
            window: Rect::new(card.x(), top, card.width(), height).expect("both windows"),
            card,
            badge,
            content_top: logical(content.into_iter().min().expect("content") - frame.top),
        }
    }

    fn drawn_symbols(&self) -> Vec<(Symbol, u32)> {
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        let Some(window) = self.window else {
            return Vec::new();
        };
        // SAFETY: a plain query of a live window.
        let dpi = unsafe { GetDpiForWindow(window) };
        let of = |window| {
            with_uia(window, |automation, root| {
                // SAFETY: plain queries over the live UI Automation tree.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    let mut symbols = Vec::new();
                    for index in 0..all.Length()? {
                        let element = all.GetElement(index)?;
                        let id = String::from_utf16_lossy(&element.CurrentAutomationId()?);
                        let symbol = match id.as_str() {
                            "BrandMark" => Symbol::BrandMark,
                            "Warning" => Symbol::Level(Level::Warning),
                            "Failure" => Symbol::Level(Level::Failure),
                            _ => continue,
                        };
                        let at = element.CurrentBoundingRectangle()?;
                        let side = tessera_ui_platform_windows::util::to_logical(
                            (at.right - at.left).unsigned_abs(),
                            dpi,
                        );
                        symbols.push((symbol, side));
                    }
                    Ok(symbols)
                }
            })
            .unwrap_or_default()
        };
        let mut symbols = of(window);
        symbols.extend(of(badge_window()));
        symbols
    }
}

impl LiveHud {
    /// The card and every element of `kinds` that stands inside it, by name, in logical pixels
    /// from the corner of the card.
    fn placed(
        &self,
        kinds: &[windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID],
    ) -> (
        tessera_core::geometry::Rect,
        Vec<(String, tessera_core::geometry::Rect)>,
    ) {
        use tessera_core::geometry::Rect;
        let window = self.window.expect("the card is shown");
        with_uia(window, |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let frame = root.CurrentBoundingRectangle()?;
                let rect = |at: windows::Win32::Foundation::RECT| {
                    let [left, top, right, bottom] = [
                        at.left - frame.left,
                        at.top - frame.top,
                        at.right - frame.left,
                        at.bottom - frame.top,
                    ]
                    .map(|side| common::uia::dip(window, side).round() as i32);
                    Rect::new(left, top, (right - left) as u32, (bottom - top) as u32)
                };
                let card = rect(frame).expect("the card has a size");
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut inside = Vec::new();
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if !kinds.contains(&element.CurrentControlType()?) {
                        continue;
                    }
                    if let Some(at) = rect(element.CurrentBoundingRectangle()?)
                        && card.intersection(at) == Some(at)
                    {
                        inside.push((element.CurrentName()?.display().to_string(), at));
                    }
                }
                Ok((card, inside))
            }
        })
        .expect("the live card")
    }
}

/// A black or a white window over the whole work area, below the cards, which stay on top.
struct Desktop(HWND);

impl Desktop {
    fn plain(dark: bool) -> Self {
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH, WHITE_BRUSH};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, RegisterClassW, WNDCLASSW, WS_EX_NOACTIVATE, WS_POPUP,
            WS_VISIBLE,
        };
        use windows::core::w;
        unsafe extern "system" fn procedure(
            window: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            // SAFETY: passes the arguments of the system on.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        let (class, brush) = if dark {
            (w!("TesseraBlackDesktop"), BLACK_BRUSH)
        } else {
            (w!("TesseraWhiteDesktop"), WHITE_BRUSH)
        };
        let area = common::work_area::work_area();
        // SAFETY: a plain class, which a second call finds registered, and a window of this thread.
        let window = unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hbrBackground: HBRUSH(GetStockObject(brush).0),
                lpszClassName: class,
                ..Default::default()
            });
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                class,
                w!("desktop"),
                WS_POPUP | WS_VISIBLE,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                None,
                None,
                None,
                None,
            )
        };
        Self(window.expect("the plain desktop"))
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0) };
    }
}

impl tessera_ui_test_support::conformance::RealizedOffer for LiveHud {
    /// The same announcement in another work area keeps its window title, so the card is read only
    /// once it has the width the core gives it there.
    fn show_in(&mut self, area: tessera_core::geometry::Rect, tree: &Tree) {
        use tessera_ui::HudSurface as _;
        let input = self.surface.input().expect("a card input");
        input.bind(std::sync::Arc::new(|_| {}));
        let screen = common::work_area::primary_work_area();
        let area = tessera_core::geometry::Rect::new(
            screen.x(),
            screen.y(),
            area.width(),
            area.height().min(screen.height()),
        );
        self.surface.place_within(area.expect("a work area"));
        tessera_ui_test_support::conformance::RealizedHud::show(self, tree);
        let room = area.expect("a work area").width();
        let wide = room
            .saturating_sub(tessera_ui::hud::SWAP_CARD_CLEARANCE)
            .min(tessera_ui::hud::SWAP_CARD_WIDTH);
        wait_until(APPEAR, || {
            (self.placed(&[]).0.width().abs_diff(wide) <= 1).then_some(())
        })
        .expect("the card takes the width of its work area");
    }
    fn whole_texts(&self) -> Vec<String> {
        use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
        let (_, inside) = self.placed(&[UIA_TextControlTypeId, UIA_ButtonControlTypeId]);
        inside.into_iter().map(|(name, _)| name).collect()
    }
    fn spoken(&self) -> String {
        tessera_ui_test_support::conformance::RealizedHud::accessible_text(self)
    }
    fn picture_names(&self) -> Vec<String> {
        use windows::Win32::UI::Accessibility::UIA_ImageControlTypeId;
        let (_, inside) = self.placed(&[UIA_ImageControlTypeId]);
        inside.into_iter().map(|(name, _)| name).collect()
    }
    fn card_and_button(
        &self,
        label: &str,
    ) -> (tessera_core::geometry::Rect, tessera_core::geometry::Rect) {
        use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
        let (card, buttons) = self.placed(&[UIA_ButtonControlTypeId]);
        let button = buttons.into_iter().find(|(name, _)| name == label);
        (card, button.expect("the button with the label").1)
    }
    fn painted(
        &mut self,
        desktop: tessera_ui::toolkit::names::ColorScheme,
        texts: &[String],
    ) -> Vec<[[u8; 3]; 2]> {
        use tessera_ui_test_support::conformance::hud::painted_label_pair;
        use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
        let window = self.window.expect("the card is shown");
        let screen = {
            let _desktop = Desktop::plain(desktop.is_dark());
            // The fade of the card ends, and the desktop is painted behind it.
            common::uia::pump_for(Duration::from_secs(1));
            common::uia::Printed::on_screen(window)
        };
        let labels = self.placed(&[UIA_TextControlTypeId]).1;
        let buttons = self.placed(&[UIA_ButtonControlTypeId]).1;
        let px = |dips: i32| common::uia::px(window, dips.unsigned_abs());
        let sample = |text: &String| {
            let named = |(name, _): &&(String, tessera_core::geometry::Rect)| name == text;
            let label = labels.iter().find(named);
            let place = label.or_else(|| buttons.iter().find(named));
            let at = place.expect("the place of the text").1;
            let (width, height) = (px(at.width() as i32), px(at.height() as i32));
            // Of a button the middle: what shows beside a rounded corner is no ink.
            let (side, end) = if label.is_none() {
                (width / 8, height / 4)
            } else {
                (0, 0)
            };
            let (x, y) = (
                screen.bounds.left + px(at.x()),
                screen.bounds.top + px(at.y()),
            );
            let (left, top) = (x + side, y + end);
            let right = (x + width - side).min(screen.bounds.right);
            let bottom = (y + height - end).min(screen.bounds.bottom);
            painted_label_pair(
                (top..bottom)
                    .flat_map(|y| (left..right).map(move |x| [x, y]))
                    .map(|[x, y]| screen.at(x, y).map(|channel| channel as u8)),
            )
        };
        texts.iter().map(sample).collect()
    }
    fn close(&mut self) {
        tessera_ui::HudSurface::destroy(&self.surface);
    }
}

/// The shared check of the press on a notice card, with a real click. The window in use stays the
/// foreground window.
fn assert_notice_press(surface: &tessera_ui_platform_windows::Win32HudSurface) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let card = || {
        [
            "Tessera: Done",
            "Work — 1 of 2 in place\nOpening Editor",
            "Work — 1 of 2 in place\nEditor unavailable",
        ]
        .into_iter()
        .find_map(window_titled)
    };
    // SAFETY: sample the foreground window without changing activation.
    let foreground = || unsafe { GetForegroundWindow() };
    let before = foreground();
    assert!(!before.0.is_null(), "a foreground window is required");
    tessera_ui_test_support::conformance::assert_notice_press_with_title(
        surface,
        || {
            common::uia::pump_for(Duration::from_secs(1));
            assert_eq!(
                foreground(),
                before,
                "the card changed the foreground window"
            );
        },
        |label, button| {
            let window = card().expect("card");
            // SAFETY: only query the current foreground window.
            assert_ne!(unsafe { GetForegroundWindow() }, window);
            use tessera_ui::toolkit::{layout::TranslationTable, names::Measure};
            use windows::Win32::UI::HiDpi::GetDpiForWindow;
            let (frame, bounds) = common::uia::with_uia(window, |automation, root| {
                let target = common::uia::named_element(automation, root, label)?;
                // SAFETY: both peers belong to the live test window on the UIA thread.
                unsafe {
                    Ok((
                        root.CurrentBoundingRectangle()?,
                        target.CurrentBoundingRectangle()?,
                    ))
                }
            })
            .expect("realized card and named child");
            assert!(
                bounds.left >= frame.left
                    && bounds.right <= frame.right
                    && bounds.top >= frame.top
                    && bounds.bottom <= frame.bottom,
                "{label}: {bounds:?} in {frame:?}"
            );
            if !button {
                assert!(bounds.right > bounds.left && bounds.bottom > bounds.top);
                assert!(!common::uia::invoke_named(window, label));
                return;
            }
            // SAFETY: the card is still on screen. UIA returns physical pixels.
            let dpi = unsafe { GetDpiForWindow(window) };
            assert_ne!(dpi, 0);
            let least = tessera_ui_windows::WinUiTranslation::default().metric(Measure::MinTarget);
            let pixels = i32::try_from((least * dpi).div_ceil(96)).unwrap();
            assert!(
                bounds.right - bounds.left >= pixels && bounds.bottom - bounds.top >= pixels,
                "{label}: {bounds:?}, minimum {pixels}px"
            );
            assert!(common::uia::invoke_named(window, label));
        },
        || card().is_some(),
    );
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_live_hud_shows_the_core_card() {
    let _window = common::uia::live_window();
    let localizer = std::sync::Arc::new(Localizer::with_locale("de"));
    let mut hud = LiveHud {
        surface: live_hud(&localizer),
        localizer: std::sync::Arc::clone(&localizer),
        window: None,
    };
    tessera_ui_test_support::conformance::assert_hud_conforms(&mut hud, &localizer);
    let card = tessera_ui::hud::HUD_CARD;
    for card in [card, card.with_more_contrast()] {
        tessera_ui_test_support::conformance::hud::assert_hud_notice_contrast(card, |spec| {
            let bgr = tessera_ui_tables::windows::Win32Translation::role(spec.role, true);
            tessera_ui::hud::HudColor {
                red: bgr as u8,
                green: (bgr >> 8) as u8,
                blue: (bgr >> 16) as u8,
                alpha_percent: spec.alpha,
            }
        });
    }
    assert_notice_press(&hud.surface);
    tessera_ui::HudSurface::destroy(&hud.surface);
}

/// The swap offer stays whole in every shipped language at 430 and 1120, in both schemes.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn swap_offer_provider_shows_the_whole_offer_in_every_language() {
    use tessera_ui::color_scheme::SchemeChoice;
    let _window = common::uia::live_window();
    for choice in [SchemeChoice::Light, SchemeChoice::Dark] {
        let _scheme = platform::notice_test_scheme(choice);
        tessera_ui_test_support::conformance::assert_swap_offer_conforms(|locale| {
            let localizer = std::sync::Arc::new(Localizer::with_locale(locale));
            LiveHud {
                surface: live_hud(&localizer),
                localizer,
                window: None,
            }
        });
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_live_hud_window_plays_the_core_timeline() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::HudSurface as _;
    use tessera_ui::hud::{Hud, HudDriver, HudNotice};
    let _window = common::uia::live_window();
    let localizer = std::sync::Arc::new(Localizer::with_locale("en"));
    let surface = live_hud(&localizer);
    let tree = Hud::tree(&HudNotice::layout_card(
        LayoutId::Tall,
        Some("Area 1"),
        None,
        &localizer,
    ));
    surface.show(&tree);
    let title = tessera_ui::hud::spoken_text(&tree, &localizer);
    wait_until(APPEAR, || window_titled(&title)).expect("the HUD window appears");
    // What the timeline starts from: a frame 0 that disagrees reads one of these windows.
    eprintln!(
        "HUD `{title}` at {:?}; windows of this process {:?}",
        window_titled(&title).map(window_opacity),
        common::uia::process_windows()
    );
    let card = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.hud;
    let driver = HudDriver::new(surface.clone(), card, Duration::from_millis(200));
    tessera_ui_test_support::conformance::assert_hud_plays_timeline(
        &driver,
        card,
        Duration::from_millis(200),
        |_| window_titled(&title).map(window_opacity),
    );
    surface.destroy();
}

/// A recorder of the live Shortcuts page, driven with native key presses.
struct LiveRecorder {
    open: Option<(tessera_ui_windows::Win32RuntimeAdapter, HWND)>,
    sent: common::Sent,
    change_prefix: String,
    cancel_prefix: String,
}

impl LiveRecorder {
    fn window(&self) -> HWND {
        self.open.as_ref().expect("the window is open").1
    }

    /// The first live button whose name starts with `prefix`, in tree order.
    fn button(&self, prefix: &str) -> Option<IUIAutomationElement> {
        use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
        with_uia(self.window(), |automation, root| {
            // SAFETY: plain queries over the live UI Automation tree.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                for index in 0..all.Length()? {
                    let element = all.GetElement(index)?;
                    if element.CurrentControlType()? == UIA_ButtonControlTypeId
                        && element
                            .CurrentName()?
                            .display()
                            .to_string()
                            .starts_with(prefix)
                    {
                        return Ok(Some(element));
                    }
                }
                Ok(None)
            }
        })
        .flatten()
    }

    /// Whether a row records: the core gives it the button that cancels.
    fn recording(&self) -> bool {
        self.button(&self.cancel_prefix).is_some()
    }

    fn focused_name(&self) -> String {
        with_uia(self.window(), |automation, _| {
            // SAFETY: reads the live focus element.
            unsafe {
                Ok(automation
                    .GetFocusedElement()?
                    .CurrentName()?
                    .display()
                    .to_string())
            }
        })
        .unwrap_or_default()
    }

    /// Focuses the first recorder, starts it as a click does and answers its name.
    fn start(&self) -> String {
        use windows::Win32::UI::Accessibility::{IUIAutomationInvokePattern, UIA_InvokePatternId};
        let recorder = wait_until(APPEAR, || self.button(&self.change_prefix))
            .expect("the Shortcuts page shows a recorder");
        assert!(
            common::uia::bring_to_foreground(self.window()),
            "the window is in front for the recorder"
        );
        // SAFETY: names, focuses and invokes a live element of this process's window.
        let name = unsafe {
            // Read before the start: the focus can be on another row while the page is built again.
            let name = recorder.CurrentName().expect("the recorder has a name");
            recorder.SetFocus().expect("the recorder takes the focus");
            recorder
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .expect("the recorder is a button")
                .Invoke()
                .expect("the recorder is pressed");
            name.display().to_string()
        };
        wait_until(APPEAR, || self.recording().then_some(())).expect("the recorder records");
        name
    }
}

fn virtual_key(key: tessera_ui::preferences::chord::ChordKey) -> u16 {
    use tessera_ui::preferences::chord::ChordKey;
    match key {
        ChordKey::Char(letter) if letter.is_ascii_alphanumeric() => {
            letter.to_ascii_uppercase() as u16
        }
        ChordKey::Function(number) => 0x6F + u16::from(number),
        ChordKey::Named(NamedKey::Escape) => 0x1B,
        ChordKey::Named(NamedKey::Tab) => 0x09,
        ChordKey::Named(NamedKey::Left) => 0x25,
        other => panic!("the recorder suite presses no {other:?}"),
    }
}

/// Sends `key` with `mods` held, through the system input queue.
fn send_chord(
    key: tessera_ui::preferences::chord::ChordKey,
    mods: tessera_ui::preferences::chord::ChordMods,
) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT,
    };
    let event = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let held: Vec<VIRTUAL_KEY> = [
        (mods.control, VK_CONTROL),
        (mods.alt, VK_MENU),
        (mods.shift, VK_SHIFT),
        (mods.super_key, VK_LWIN),
    ]
    .into_iter()
    .filter_map(|(on, vk)| on.then_some(vk))
    .collect();
    let key = VIRTUAL_KEY(virtual_key(key));
    let mut events: Vec<INPUT> = held
        .iter()
        .map(|vk| event(*vk, KEYBD_EVENT_FLAGS(0)))
        .collect();
    events.push(event(key, KEYBD_EVENT_FLAGS(0)));
    events.push(event(key, KEYEVENTF_KEYUP));
    events.extend(held.iter().rev().map(|vk| event(*vk, KEYEVENTF_KEYUP)));
    // SAFETY: initialized keyboard inputs with the declared ABI size.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, events.len(), "the key presses are delivered");
}

/// The accelerator of the last shortcut change the window submitted, if any.
fn submitted(sent: &common::Sent, before: usize) -> Option<String> {
    use tessera_ui::preferences::PreferencesChange;
    sent.borrow()
        .iter()
        .skip(before)
        .find_map(|change| match change {
            PreferencesChange::SetShortcut { accelerator, .. }
            | PreferencesChange::SetCommandShortcut { accelerator, .. } => {
                Some(accelerator.clone())
            }
            _ => None,
        })
}

impl tessera_ui_test_support::conformance::NativeRecorder for LiveRecorder {
    fn record(
        &mut self,
        key: tessera_ui::preferences::chord::ChordKey,
        mods: tessera_ui::preferences::chord::ChordMods,
    ) -> tessera_ui_test_support::conformance::RecorderOutcome {
        use tessera_ui::preferences::chord::{ChordKey, ChordMods};
        use tessera_ui_test_support::conformance::RecorderOutcome;
        let recorder_name = self.start();
        let before = self.sent.borrow().len();
        send_chord(key, mods);
        let window = Duration::from_millis(1500);
        let recorded = wait_until(window, || submitted(&self.sent, before));
        eprintln!(
            "pressed {key:?} {mods:?} on {recorder_name:?}: submitted {recorded:?}, recording {}, changes {:?}, focus {}",
            self.recording(),
            &self.sent.borrow()[before..],
            focus_report(self.window())
        );
        if let Some(accelerator) = recorded {
            return RecorderOutcome::Recorded(accelerator);
        }
        if !self.recording() {
            // A recorder that stopped keeps the focus on Escape and lets it go on Tab.
            return if self.focused_name() == recorder_name {
                RecorderOutcome::Cancelled
            } else {
                RecorderOutcome::Left
            };
        }
        // Still recording: a chord the core always records ends it, so the next press
        // starts from a stopped recorder.
        let probe = ChordMods {
            control: true,
            alt: true,
            shift: false,
            super_key: false,
        };
        let before = self.sent.borrow().len();
        send_chord(ChordKey::Function(12), probe);
        let _ = wait_until(window, || submitted(&self.sent, before));
        RecorderOutcome::StillRecording
    }
}

fn live_recorder() -> LiveRecorder {
    let localizer = Localizer::with_locale("en");
    let marker = "\u{1}";
    let prefix = |id: tessera_i18n::Message| {
        let text = localizer.text_with(id, &tessera_i18n::fluent_args!["action" => marker]);
        text[..text.find(marker).expect("the name holds the action")]
            .trim_end_matches('\u{2068}')
            .to_owned()
    };
    let sent = common::Sent::default();
    LiveRecorder {
        open: Some(open_live_sending(
            tessera_ui::SectionId::Shortcuts,
            std::rc::Rc::clone(&sent),
            |_| {},
        )),
        sent,
        change_prefix: prefix(tessera_i18n::ids::UI_SHORTCUT_CHANGE_FOR),
        cancel_prefix: prefix(tessera_i18n::ids::UI_SHORTCUT_CANCEL_FOR),
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_live_recorder_stops_on_a_search_edit_without_saving() {
    let name = Localizer::with_locale("en").text(tessera_i18n::ids::UI_SHORTCUTS_FILTER);

    let _window = common::uia::live_window();
    let mut recorder = live_recorder();
    recorder.start();
    let before = recorder.sent.borrow().len();
    with_uia(recorder.window(), |automation, root| {
        // SAFETY: edit the named Shortcuts filter in this test window.
        unsafe {
            let filter = common::uia::named_condition(automation, &name)?;
            let field = root.FindFirst(TreeScope_Descendants, &filter)?;
            field.SetFocus()?;
            let value =
                field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?;
            value.SetValue(&windows::core::BSTR::from(" "))?;
            assert_eq!(value.CurrentValue()?.display().to_string(), " ");
            Ok(())
        }
    })
    .expect("the filter accepts the edit");
    wait_until(APPEAR, || (!recorder.recording()).then_some(()))
        .expect("editing the filter cancels capture");
    assert_eq!(recorder.sent.borrow().len(), before);
    destroy_live(recorder.open.take());
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_live_recorder_follows_the_core_chord_grammar() {
    let _window = common::uia::live_window();
    let mut recorder = live_recorder();
    tessera_ui_test_support::conformance::assert_recorder_follows_core(&mut recorder);
    destroy_live(recorder.open.take());
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn the_reorder_hint_draws_the_core_keycaps() {
    use tessera_ui_test_support::conformance::{assert_reorder_hint_keycaps, sweep};

    let _window = common::uia::live_window();
    let tree = sweep::<tessera_ui_windows::WinUiProfile>(tessera_ui::Platform::Windows)
        .find(|page| page.section == tessera_ui::SectionId::Layouts)
        .expect("the sweep has the Layouts page")
        .tree;
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let _owner = platform::open_trees(&model, vec![tree.clone()])
        .expect("the WinUI preferences window opens");
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    assert_reorder_hint_keycaps(&tree, &localizer, |node| {
        let keycap = format!("{}#keycap", node.id);
        wait_until(APPEAR, || {
            with_uia(window, |automation, root| {
                // SAFETY: reads the automation tree of this test's live window.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    for index in 0..all.Length()? {
                        let element = all.GetElement(index)?;
                        if element.CurrentAutomationId()?.display().to_string() == keycap {
                            return Ok(Some(element.CurrentName()?.display().to_string()));
                        }
                    }
                    Ok(None)
                }
            })
            .flatten()
        })
    });
}

#[test]
fn undo_notice_keyboard_and_long_question() {
    tessera_ui_test_support::conformance::assert_undo_conforms::<tessera_ui_windows::WinUiProfile>(
    );
}
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn a_control_that_is_off_says_why() {
    use tessera_ui_test_support::conformance::{ShownReason, assert_disabled_reason_conforms};

    let _window = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    assert_disabled_reason_conforms::<tessera_ui_windows::WinUiProfile>(
        tessera_ui::Platform::Windows,
        |step| {
            let mut model = step.model.clone();
            model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
            let _owner = platform::open_trees(&model, vec![step.tree.clone()])
                .expect("the WinUI preferences window opens");
            let window =
                wait_until(APPEAR, process_window).expect("the preferences window appears");
            // A control at the end of a row has no id of its own: its name finds it.
            let names: Vec<(String, bool)> = step
                .rows
                .iter()
                .map(|row| {
                    let control = step.tree.get(&row.control).expect("the control stays");
                    let name = control
                        .accessible_name
                        .as_ref()
                        .or(control.text.as_ref())
                        .expect("the control has a name")
                        .resolve(&localizer);
                    (name, control.enabled)
                })
                .collect();
            let shown = wait_until(APPEAR, || {
                let said: Vec<([String; 3], bool)> = with_uia(window, |automation, root| {
                    // SAFETY: plain queries over the live UI Automation tree.
                    unsafe {
                        let all = root
                            .FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                        (0..all.Length()?)
                            .map(|index| {
                                let element = all.GetElement(index)?;
                                let texts = [
                                    element.CurrentAutomationId()?.display().to_string(),
                                    element.CurrentName()?.display().to_string(),
                                    element.CurrentHelpText()?.display().to_string(),
                                ];
                                Ok((texts, element.CurrentIsEnabled()?.as_bool()))
                            })
                            .collect()
                    }
                })?;
                step.rows
                    .iter()
                    .zip(&names)
                    .map(|(row, (name, enabled))| {
                        let named: Vec<_> = said
                            .iter()
                            .filter(|([_, said, _], _)| said == name)
                            .collect();
                        // The element around a control has its name too and is never off.
                        let available = named.iter().all(|(_, enabled)| *enabled);
                        if named.is_empty() || available != *enabled {
                            return None;
                        }
                        let line = row.line.to_string();
                        Some(ShownReason {
                            line: said
                                .iter()
                                .find(|([id, ..], _)| *id == line)
                                .map(|([_, text, _], _)| text.clone()),
                            description: named
                                .iter()
                                .map(|([.., help], _)| help.clone())
                                .find(|help| !help.is_empty())
                                .unwrap_or_default(),
                        })
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .expect("the window shows the controls, and each is off when the core turns it off");
            close(window);
            shown
        },
    );
}

/// Each recorder of the Shortcuts page reads its keys, or that it has none, in the live window.
#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn a_recorder_reads_its_keys_or_that_it_has_none() {
    use tessera_ui_test_support::conformance::{assert_recorders_are_read, recorders};

    let _window = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    assert_recorders_are_read::<tessera_ui_windows::WinUiProfile>(
        tessera_ui::Platform::Windows,
        |model, tree| {
            let mut model = model.clone();
            model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
            let _owner = platform::open_trees(&model, vec![tree.clone()])
                .expect("the WinUI preferences window opens");
            let window =
                wait_until(APPEAR, process_window).expect("the preferences window appears");
            let names: Vec<String> = recorders(tree)
                .map(|node| {
                    let name = node.accessible_name.as_ref().or(node.text.as_ref());
                    name.expect("a recorder has a name").resolve(&localizer)
                })
                .collect();
            let read = wait_until(APPEAR, || {
                let said: Vec<(String, String)> = with_uia(window, |automation, root| {
                    // SAFETY: plain queries over the live UI Automation tree.
                    unsafe {
                        let all = root
                            .FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                        (0..all.Length()?)
                            .map(|index| {
                                let element = all.GetElement(index)?;
                                Ok((
                                    element.CurrentName()?.display().to_string(),
                                    element.CurrentHelpText()?.display().to_string(),
                                ))
                            })
                            .collect()
                    }
                })?;
                names
                    .iter()
                    .map(|name| {
                        // The element around a recorder and its Change button have its name too.
                        let mut named = said.iter().filter(|(said, _)| said == name).peekable();
                        named.peek()?;
                        let help = named.map(|(_, help)| help).find(|help| !help.is_empty());
                        Some((name.clone(), help.cloned().unwrap_or_default()))
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .expect("the window shows every recorder of the page");
            close(window);
            read
        },
    );
}

#[test]
fn page_notice_looks_and_values() {
    use windows_reactor::test::{
        ComponentHost, ObjectType, PropertyId, PropertyValue, RecordingAdapter,
    };
    use windows_reactor::{Component, ComponentContext, View, ViewContext, component};
    struct Page;
    impl Component for Page {
        type Input = Tree;
        type Message = ();
        fn create(_: &Tree, _: &ComponentContext<Self>) -> Self {
            Self
        }
        fn view(&self, tree: &Tree, _: &mut ViewContext<Self>) -> View {
            platform::recorded_tree(tree.clone())
        }
    }
    let _scheme = platform::notice_test_scheme(tessera_ui::color_scheme::SchemeChoice::Light);
    let drawn =
        tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Windows);
    let mut host: Option<ComponentHost<RecordingAdapter>> = None;
    tessera_ui_test_support::conformance::assert_page_notices(&drawn, 9, 0, |tree, _level| {
        if let Some(page) = &mut host {
            page.update_input::<Page>(&"page".into(), tree.clone());
        } else {
            host = Some(ComponentHost::mount(
                RecordingAdapter::new(),
                [component::<Page>("page", tree.clone())],
            ));
        }
        let graph = host.as_ref().expect("mounted page").runtime().graph();
        let property = |object, id| {
            graph
                .properties(object)?
                .iter()
                .find(|p| p.id == id)
                .map(|p| &p.value)
        };
        let mut icons = graph
            .objects()
            .filter(|&object| graph.kind(object) == Some(ObjectType::Image));
        let icon = icons.next().expect("one icon");
        assert!(icons.next().is_none());
        assert!(matches!(
            property(icon, PropertyId::Source),
            Some(PropertyValue::ImageSource(_))
        ));
        let id = PropertyValue::String(tree.root().id.to_string().into());
        let mut bands = graph
            .objects()
            .filter(|&object| property(object, PropertyId::AutomationId) == Some(&id));
        let outer = bands.next().expect("notice");
        assert!(bands.next().is_none());
        let band = graph
            .child(outer, windows_reactor::test::RelationId::Content)
            .expect("banner border");
        let Some(PropertyValue::String(name)) = property(band, PropertyId::AutomationName) else {
            panic!("notice name")
        };
        ((band, icon), name.to_string())
    });
}

#[test]
#[ignore = "needs a Windows desktop session"]
fn assert_shortcut_states() {
    use tessera_ui::preferences::pages::shortcuts::{bases_toggle_id, chip_id, page_id};
    use windows::Win32::UI::Accessibility::{
        IUIAutomationTogglePattern, ToggleState_Off, ToggleState_On, UIA_AutomationIdPropertyId,
        UIA_TogglePatternId,
    };
    use windows::core::Interface;

    let _window = common::uia::live_window();
    let open = open_live(tessera_ui::SectionId::Shortcuts);
    let page = page_id(&tessera_ui::preferences::pages::dialogs::window_id().child("content"));
    let ids = [
        chip_id(&page, "primary"),
        chip_id(&page, "all"),
        bases_toggle_id(&page),
    ];
    let read = |press: Option<usize>| {
        with_uia(open.1, |automation, root| {
            let mut states = Vec::new();
            // SAFETY: each pattern belongs to the live window on this UIA thread.
            unsafe {
                for (index, id) in ids.iter().enumerate() {
                    let condition = automation.CreatePropertyCondition(
                        UIA_AutomationIdPropertyId,
                        &VARIANT::from(id.to_string().as_str()),
                    )?;
                    let element = root.FindFirst(TreeScope_Descendants, &condition)?;
                    let toggle = element
                        .GetCurrentPattern(UIA_TogglePatternId)?
                        .cast::<IUIAutomationTogglePattern>()?;
                    states.push(toggle.CurrentToggleState()?);
                    if press == Some(index) {
                        toggle.Toggle()?;
                        break;
                    }
                }
            }
            Ok(states)
        })
    };
    let on = ToggleState_On;
    let off = ToggleState_Off;
    for (press, expected) in [
        (None, [on, off, off]),
        (Some(1), [off, on, off]),
        (Some(0), [on, off, off]),
        // WinUI clears a pressed toggle; the chosen segment must come back.
        (Some(0), [on, off, off]),
        (Some(2), [on, off, on]),
        (Some(2), [on, off, off]),
    ] {
        if press.is_some() {
            read(press).expect("one press");
        }
        wait_until(APPEAR, || {
            (read(None)?.as_slice() == expected).then_some(())
        })
        .expect("the chosen filter and the bases fold follow the page");
    }
    destroy_live(Some(open));
}

#[test]
#[ignore = "needs a Windows desktop session"]
fn layouts_list_and_card_start_together_in_german() {
    assert_layout_tops("de");
}

#[test]
#[ignore = "needs a Windows desktop session"]
fn layouts_list_and_card_start_together_in_english() {
    assert_layout_tops("en");
}

fn assert_layout_tops(locale: &str) {
    use std::rc::Rc;
    use tessera_ui::preferences::pages::{layouts, layouts_state::LayoutsPageState};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_windows::WinUiProfile;
    use windows::Win32::UI::Accessibility::UIA_AutomationIdPropertyId;
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOZORDER, SetWindowPos};

    let _window = common::uia::live_window();
    let content = tessera_ui::preferences::pages::dialogs::window_id().child("content");
    let page = layouts::page_id(&content);
    let ui = UiModel::for_locale(locale);
    let model = ui.preferences.clone();
    let draft = PreferencesDraft::from_model(ui);
    let state = LayoutsPageState::<WinUiProfile>::new(
        content,
        Rc::new(Localizer::with_locale(locale)),
        Box::new(move || draft.clone()),
    )
    .expect("layouts");
    let _owner = platform::open_trees(&model, vec![state.tree().clone()]).expect("open layouts");
    let window = wait_until(APPEAR, process_window).expect("window");
    // SAFETY: resize only the live window owned by this test.
    unsafe {
        SetWindowPos(
            window,
            None,
            0,
            0,
            common::uia::px(window, 1120),
            common::uia::px(window, 760),
            SWP_NOMOVE | SWP_NOZORDER,
        )
        .expect("set the reference window size");
    }
    common::uia::pump_for(Duration::from_millis(250));
    let split = state.tree().get(&layouts::split_id(&page)).expect("split");
    let (list, card, title, hint) = wait_until(APPEAR, || {
        with_uia(window, |automation, root| {
            // The row of the title has no name, and UI Automation leaves a group without one out:
            // read the title in it.
            // SAFETY: read the rectangles of four descendants on the UIA thread.
            let bounds = |id: NodeId| unsafe {
                let condition = automation.CreatePropertyCondition(
                    UIA_AutomationIdPropertyId,
                    &VARIANT::from(id.to_string().as_str()),
                )?;
                root.FindFirst(TreeScope_Descendants, &condition)?
                    .CurrentBoundingRectangle()
            };
            Ok((
                bounds(layouts::gallery_id(&page))?,
                bounds(layouts::detail_id(&page))?,
                bounds(split.children[0].children[0].children[0].id.clone())?,
                bounds(split.children[1].children[0].id.clone())?,
            ))
        })
        .filter(|(list, card, title, hint)| {
            title.bottom > title.top
                && hint.bottom > hint.top
                && list.right > list.left
                && card.left >= list.right
                && card.right > card.left
        })
    })
    .expect("two visible columns");
    eprintln!("{locale}: list {list:?}, card {card:?}, title {title:?}, hint {hint:?}");
    assert!(
        title.bottom <= list.top && hint.bottom <= card.top,
        "title {title:?} over list {list:?}, hint {hint:?} over card {card:?}"
    );
    assert!(
        list.top.abs_diff(card.top) <= 1,
        "list {list:?}, card {card:?}"
    );
}

#[test]
fn permission_level_colors() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::Color;
    use tessera_ui_windows::preferences::WinUiThemePalette;
    use windows_reactor::{Border, TextBlock};
    let (track, fill, _) = DrawnValues::for_design(tessera_ui::Design::Windows).levels();
    // Without a report the role falls back to the Fluent default, and the pill reads the system.
    tessera_ui::accent::report_system_accent([0xc4, 0x2b, 0x1c]);
    let accent = WinUiThemePalette::brush(fill);
    let (filled, lettered) = tessera_ui::accent::accent_fill([accent.r, accent.g, accent.b]);
    for checked in [false, true] {
        let (ground, text) = if checked {
            (
                windows_reactor::Color::rgb(filled[0], filled[1], filled[2]),
                windows_reactor::Color::rgb(lettered[0], lettered[1], lettered[2]),
            )
        } else {
            (
                WinUiThemePalette::brush(track),
                WinUiThemePalette::brush(Color::Text),
            )
        };
        let expected = Border::new().background(ground).content(
            TextBlock::new()
                .text("See")
                .foreground(text)
                .horizontal_alignment(windows_reactor::HorizontalAlignment::Center),
        );
        assert_eq!(
            WinUiThemePalette::level_label("See".to_owned(), checked),
            expected
        );
    }
}
