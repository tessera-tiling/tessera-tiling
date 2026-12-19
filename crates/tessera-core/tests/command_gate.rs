// SPDX-License-Identifier: GPL-3.0-or-later
//! The command gate port: the null gate allows every command, and a gate's
//! refusal reaches the caller unchanged.

use tessera_core::Command;
use tessera_core::actions::CustomCommand;
use tessera_core::gate::{AllowAll, CommandGate, GateDecision, GateRefusal};

/// A gate that refuses one command and allows every other, as an extension does.
struct RefusesRelaunch;

impl CommandGate for RefusesRelaunch {
    fn decide(&self, command: &Command) -> GateDecision {
        match command {
            Command::Relaunch => GateDecision::Refused(GateRefusal {
                message_id: "error-command-unavailable",
                exit_status: 1,
            }),
            _ => GateDecision::Allowed,
        }
    }
}

fn commands() -> Vec<Command> {
    vec![
        Command::Relaunch,
        Command::ToggleTiling,
        Command::SavePreset("work".into()),
        Command::CustomLayoutCommand(CustomCommand::Command1),
    ]
}

#[test]
fn the_null_gate_allows_every_command() {
    for command in commands() {
        assert_eq!(
            AllowAll.decide(&command),
            GateDecision::Allowed,
            "{command:?}"
        );
    }
}

#[test]
fn a_gate_refuses_only_the_commands_it_owns() {
    let decisions: Vec<_> = commands()
        .iter()
        .map(|command| RefusesRelaunch.decide(command))
        .collect();
    assert_eq!(
        decisions,
        vec![
            GateDecision::Refused(GateRefusal {
                message_id: "error-command-unavailable",
                exit_status: 1,
            }),
            GateDecision::Allowed,
            GateDecision::Allowed,
            GateDecision::Allowed,
        ]
    );
}
