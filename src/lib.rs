//! Calculator and unit converter for Ferrocord.
//!
//! `/calc <expression>` and `/conv <value> <unit> [to] <unit>` insert the
//! answer into the composer. Nothing is ever sent by the plugin.
//!
//! The logic lives in pure modules ([`expr`], [`units`], [`format`]) that are
//! unit-tested on the host; this file is the thin wasm glue.

pub mod expr;
pub mod format;
pub mod units;

use ferrocord_plugin_sdk::prelude::*;

use format::Settings;

/// The host rejects toasts over 200 characters.
const TOAST_MAX: usize = 200;

fn toast(text: &str) {
    let t: String = text.chars().take(TOAST_MAX).collect();
    let _ = host::toast(&t);
}

/// Runs a command with explicit settings; `Ok` is the text to insert.
pub fn handle(name: &str, args: &str, settings: &Settings) -> Option<Result<String, String>> {
    match name {
        "calc" => Some(format::run_calc(args, settings)),
        "conv" => Some(format::run_conv(args, settings)),
        _ => None,
    }
}

#[derive(Default)]
pub struct Calc;

impl Plugin for Calc {
    fn command(&mut self, cmd: CommandInput) {
        let settings = Settings::from_lookup(host::setting);
        match handle(&cmd.name, &cmd.args, &settings) {
            Some(Ok(text)) => {
                if host::composer_insert(&text).is_err() {
                    toast("Could not insert the result into the message box.");
                }
            }
            Some(Err(msg)) => toast(&msg),
            None => {}
        }
    }
}

register_plugin!(Calc);

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocord_plugin_sdk::abi::{self, TextReq, op};

    #[test]
    fn command_inserts_into_the_composer() {
        let mut p = Calc;
        p.command(CommandInput {
            name: "calc".into(),
            args: "2+2".into(),
            ..Default::default()
        });
        let calls = host::testing::take_calls();
        let ins: Vec<_> = calls
            .iter()
            .filter(|(o, _)| *o == op::COMPOSER_INSERT)
            .collect();
        assert_eq!(ins.len(), 1);
        let t: TextReq = abi::decode(&ins[0].1).unwrap();
        assert_eq!(t.text, "2+2 = 4");
        // never sends
        assert!(calls.iter().all(|(o, _)| *o != op::SEND_MESSAGE));
    }

    #[test]
    fn errors_become_one_toast_and_no_insert() {
        let mut p = Calc;
        p.command(CommandInput {
            name: "conv".into(),
            args: "5 km kg".into(),
            ..Default::default()
        });
        let calls = host::testing::take_calls();
        assert!(calls.iter().all(|(o, _)| *o != op::COMPOSER_INSERT));
        let toasts: Vec<_> = calls.iter().filter(|(o, _)| *o == op::TOAST).collect();
        assert_eq!(toasts.len(), 1);
        let t: TextReq = abi::decode(&toasts[0].1).unwrap();
        assert_eq!(t.text, "can't convert km to kg");
    }

    #[test]
    fn unknown_commands_do_nothing() {
        let mut p = Calc;
        p.command(CommandInput {
            name: "other".into(),
            ..Default::default()
        });
        assert!(
            host::testing::take_calls()
                .iter()
                .all(|(o, _)| *o == op::GET_SETTING)
        );
    }

    #[test]
    fn long_error_toasts_are_truncated() {
        let long = "x".repeat(400);
        toast(&long);
        let calls = host::testing::take_calls();
        let t: TextReq = abi::decode(&calls[0].1).unwrap();
        assert_eq!(t.text.chars().count(), TOAST_MAX);
    }
}
