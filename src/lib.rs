//! Calculator and unit converter for Ferrocord.
//!
//! `/calc <expression>` and `/conv <value> <unit> [to] <unit>` insert the
//! answer into the composer. Nothing is ever sent by the plugin.
//!
//! The logic lives in pure modules ([`expr`], [`units`], [`format`]) that are
//! unit-tested on the host; this file is the thin wasm glue.

pub mod expr;
pub mod format;
pub mod lang;
pub mod units;

use ferrocord_plugin_sdk::prelude::*;

use format::Settings;
use lang::Lang;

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
pub struct Calc {
    lang: Lang,
}

impl Calc {
    fn settings(&self) -> Settings {
        Settings::from_lookup(host::setting, self.lang)
    }

    /// Inserts `Ok` text into the message box, or toasts the error.
    fn deliver(&self, result: Result<String, String>, settings: &Settings) {
        match result {
            Ok(text) => {
                if host::composer_insert(&format::finish(text, settings)).is_err() {
                    toast(self.lang.pick(
                        "Could not insert the result into the message box.",
                        "No se pudo insertar el resultado en el cuadro de mensaje.",
                    ));
                }
            }
            Err(msg) => toast(&msg),
        }
    }
}

impl Plugin for Calc {
    fn load(&mut self, info: LoadInfo) {
        self.lang = Lang::from_locale(&info.locale);
    }

    fn command(&mut self, cmd: CommandInput) {
        let settings = self.settings();
        if let Some(result) = handle(&cmd.name, &cmd.args, &settings) {
            self.deliver(result, &settings);
        }
    }

    fn action(&mut self, input: ActionInput) {
        if input.action != "calc-message" {
            return;
        }
        let settings = self.settings();
        self.deliver(
            format::run_message(&input.message.content, &settings),
            &settings,
        );
    }
}

register_plugin!(Calc);

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocord_plugin_sdk::abi::{self, TextReq, op};

    #[test]
    fn command_inserts_into_the_composer() {
        let mut p = Calc::default();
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
        assert_eq!(t.text, "2+2 = 4 ");
        // never sends
        assert!(calls.iter().all(|(o, _)| *o != op::SEND_MESSAGE));
    }

    #[test]
    fn errors_become_one_toast_and_no_insert() {
        let mut p = Calc::default();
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

    fn texts_of(calls: &[(i32, Vec<u8>)], o: i32) -> Vec<String> {
        calls
            .iter()
            .filter(|(op, _)| *op == o)
            .map(|(_, b)| abi::decode::<TextReq>(b).unwrap().text)
            .collect()
    }

    #[test]
    fn spanish_ui_gets_spanish_toasts_and_separators() {
        let mut p = Calc::default();
        p.load(LoadInfo {
            locale: "es".into(),
            ..Default::default()
        });
        p.command(CommandInput {
            name: "calc".into(),
            args: "1/0".into(),
            ..Default::default()
        });
        p.command(CommandInput {
            name: "calc".into(),
            args: "7/2".into(),
            ..Default::default()
        });
        let calls = host::testing::take_calls();
        assert_eq!(texts_of(&calls, op::TOAST), ["división entre cero"]);
        // the recorder returns no settings: "auto" follows the UI language
        assert_eq!(texts_of(&calls, op::COMPOSER_INSERT), ["7/2 = 3,5 "]);
    }

    #[test]
    fn message_action_inserts_only_clear_math() {
        let mut p = Calc::default();
        let msg = |content: &str| ActionInput {
            action: "calc-message".into(),
            message: MessageInfo {
                content: content.into(),
                ..Default::default()
            },
        };
        p.action(msg("15% of 230"));
        p.action(msg("see you at 5"));
        p.action(ActionInput {
            action: "other".into(),
            ..msg("2+2")
        });
        let calls = host::testing::take_calls();
        assert_eq!(
            texts_of(&calls, op::COMPOSER_INSERT),
            ["15% of 230 = 34.5 "]
        );
        assert_eq!(
            texts_of(&calls, op::TOAST),
            ["No clear math expression in this message"]
        );
    }

    #[test]
    fn unknown_commands_do_nothing() {
        let mut p = Calc::default();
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
