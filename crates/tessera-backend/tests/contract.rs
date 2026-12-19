// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 2 backend port contract suites, consolidated from per-contract files.

#[path = "adapter_semantics_contract.rs"]
mod adapter_semantics_contract;
#[path = "all_backend_ids_and_traces_contract.rs"]
mod all_backend_ids_and_traces_contract;
#[path = "atomic_capabilities_contract.rs"]
mod atomic_capabilities_contract;
#[path = "capability_matrix_and_unsupported_contract.rs"]
mod capability_matrix_and_unsupported_contract;
#[path = "contract_cases.rs"]
mod contract_cases;
#[path = "contract_reference.rs"]
mod contract_reference;
#[path = "decorations_contract.rs"]
mod decorations_contract;
#[path = "error_capability_contract.rs"]
mod error_capability_contract;
#[path = "event_gate_contract.rs"]
mod event_gate_contract;
#[path = "event_loss_contract.rs"]
mod event_loss_contract;
#[path = "event_queue_contract.rs"]
mod event_queue_contract;
#[path = "inspection_contract.rs"]
mod inspection_contract;
#[path = "operation_outcome_contract.rs"]
mod operation_outcome_contract;
#[path = "output_geometry_contract.rs"]
mod output_geometry_contract;
#[path = "picker_contract.rs"]
mod picker_contract;
#[path = "pointer_contract.rs"]
mod pointer_contract;
#[path = "trace_contract.rs"]
mod trace_contract;
#[path = "traits_contract.rs"]
mod traits_contract;
#[path = "wake_limits_contract.rs"]
mod wake_limits_contract;

/// With or without its optional facet, each fake declares exactly what its driver exposes: a
/// required facet it claims is one it hands out.
#[rstest::rstest]
#[case::decorations_with(&decorations_contract::FACTORY_WITH)]
#[case::decorations_without(&decorations_contract::FACTORY_WITHOUT)]
#[case::picker_with(&picker_contract::FACTORY_WITH)]
#[case::picker_without(&picker_contract::FACTORY_WITHOUT)]
#[case::inspection_with(&inspection_contract::FACTORY_WITH)]
#[case::inspection_without(&inspection_contract::FACTORY_WITHOUT)]
fn the_fakes_expose_exactly_what_they_declare(
    #[case] factory: &dyn tessera_backend::registry::BackendFactory,
) {
    assert_eq!(
        tessera_backend_test_support::contract::factory_declaration_mismatches(factory)
            .expect("the fake opens"),
        Vec::<String>::new()
    );
}
