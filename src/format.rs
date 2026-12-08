//! Number formatting and the plugin's settings (pure, host-testable).

use ferrocord_plugin_sdk::abi::SettingValue;

use crate::expr::{self, MAX_LEN, Options};
use crate::lang::Lang;
use crate::units;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    /// `1,234.5`
    English,
    /// `1.234,5`
    Spanish,
}

impl Locale {
    fn decimal(self) -> char {
        match self {
            Self::English => '.',
            Self::Spanish => ',',
        }
    }

    fn thousands(self) -> char {
        match self {
            Self::English => ',',
            Self::Spanish => '.',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub locale: Locale,
    /// Group the integer part in thousands.
    pub group_digits: bool,
    /// Insert only the result, not `<expression> = `.
    pub result_only: bool,
    pub radians: bool,
    /// Most decimals shown (0..=12).
    pub precision: usize,
    /// End the inserted text with a space so the user can keep typing.
    pub trailing_space: bool,
    /// Language of toasts (from `LoadInfo.locale`).
    pub lang: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: Locale::English,
            group_digits: true,
            result_only: false,
            radians: false,
            precision: 10,
            trailing_space: true,
            lang: Lang::En,
        }
    }
}

impl Settings {
    /// Reads the settings through `get` (the host's `get_setting`);
    /// anything missing or of the wrong type keeps its default. `lang` is
    /// the app's UI language: it picks the toast language and, while the
    /// number format is `auto` (the default), the separators too.
    pub fn from_lookup(get: impl Fn(&str) -> Option<SettingValue>, lang: Lang) -> Self {
        let mut s = Self {
            lang,
            locale: match lang {
                Lang::En => Locale::English,
                Lang::Es => Locale::Spanish,
            },
            ..Self::default()
        };
        // "auto" (or anything unknown) keeps the UI language's format.
        if let Some(SettingValue::Str(v)) = get("locale") {
            match v.as_str() {
                "spanish" => s.locale = Locale::Spanish,
                "english" => s.locale = Locale::English,
                _ => {}
            }
        }
        if let Some(SettingValue::Bool(b)) = get("trailing_space") {
            s.trailing_space = b;
        }
        if let Some(SettingValue::Bool(b)) = get("group_digits") {
            s.group_digits = b;
        }
        if let Some(SettingValue::Bool(b)) = get("result_only") {
            s.result_only = b;
        }
        if let Some(SettingValue::Str(v)) = get("angle_unit") {
            s.radians = v == "radians";
        }
        if let Some(SettingValue::Int(n)) = get("precision") {
            s.precision = n.clamp(0, 12) as usize;
        }
        s
    }
}

fn group(int: &str, sep: char) -> String {
    let n = int.len();
    let mut out = String::with_capacity(n + n / 3);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Formats a finite number: up to `precision` decimals (never more than 15
/// significant digits), trailing zeros dropped, scientific notation for
/// very large or very small magnitudes.
pub fn format_number(v: f64, locale: Locale, group_digits: bool, precision: usize) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".to_owned();
    }
    let neg = v < 0.0;
    let a = v.abs();
    let body = if !(1e-4..1e15).contains(&a) {
        let s = format!("{a:.5e}");
        let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
        let mant = if mant.contains('.') {
            mant.trim_end_matches('0').trim_end_matches('.')
        } else {
            mant
        };
        format!("{}e{exp}", mant.replace('.', &locale.decimal().to_string()))
    } else {
        let int_digits = if a >= 1.0 {
            a.log10().floor() as usize + 1
        } else {
            1
        };
        let decimals = precision.min(15usize.saturating_sub(int_digits));
        let s = format!("{a:.decimals$}");
        let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
        let frac = frac.trim_end_matches('0');
        let int = if group_digits {
            group(int, locale.thousands())
        } else {
            int.to_owned()
        };
        if frac.is_empty() {
            int
        } else {
            format!("{int}{}{frac}", locale.decimal())
        }
    };
    if neg && body != "0" {
        format!("-{body}")
    } else {
        body
    }
}

/// Appends the trailing space when the setting asks for it.
pub fn finish(text: String, s: &Settings) -> String {
    if s.trailing_space && !text.ends_with(' ') {
        format!("{text} ")
    } else {
        text
    }
}

/// Whether a whole message reads clearly as arithmetic (so the message menu
/// action may evaluate it): at least a digit, an operator or parentheses,
/// and not a date, phone number or version like `08/12/2026` or `555-1234`.
/// Returns the expression with a trailing `=` / `?` removed.
pub fn math_in_message(content: &str) -> Option<&str> {
    let t = content.trim().trim_end_matches(['=', '?']).trim();
    if t.is_empty() || t.chars().count() > MAX_LEN || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // Only digits and separators: dates, phone numbers, versions, ranges.
    if t.chars()
        .all(|c| c.is_ascii_digit() || "/-.,:+ ".contains(c))
        && !t.contains(" + ")
        && !t.contains(" - ")
        && !t.contains(" / ")
    {
        return None;
    }
    let spaced = |op: char| {
        let cs: Vec<char> = t.chars().collect();
        (1..cs.len().saturating_sub(1)).any(|i| cs[i] == op && cs[i - 1] == ' ' && cs[i + 1] == ' ')
    };
    let marked = t.contains(['*', '^', '%', '(', '/', '+']) || spaced('-');
    marked.then_some(t)
}

/// A message's text -> the text to insert, or the toast message.
pub fn run_message(content: &str, s: &Settings) -> Result<String, String> {
    // Anything that does not evaluate cleanly is "not math", not an error.
    math_in_message(content)
        .and_then(|expr| run_calc(expr, s).ok())
        .ok_or_else(|| {
            s.lang
                .pick(
                    "No clear math expression in this message",
                    "No hay una expresión matemática clara en este mensaje",
                )
                .to_owned()
        })
}

/// `/calc` -> the text to insert, or the error message for a toast.
pub fn run_calc(args: &str, s: &Settings) -> Result<String, String> {
    let expr_text = args.split_whitespace().collect::<Vec<_>>().join(" ");
    let v =
        expr::eval(&expr_text, Options { radians: s.radians }).map_err(|e| e.message(s.lang))?;
    let result = format_number(v, s.locale, s.group_digits, s.precision);
    Ok(if s.result_only {
        result
    } else {
        format!("{expr_text} = {result}")
    })
}

/// `/conv` -> the text to insert, or the error message for a toast.
pub fn run_conv(args: &str, s: &Settings) -> Result<String, String> {
    let c = units::run(args).map_err(|e| e.message(s.lang))?;
    let result = format_number(c.result, s.locale, s.group_digits, s.precision);
    Ok(if s.result_only {
        format!("{result} {}", c.to_text)
    } else {
        format!("{} {} = {result} {}", c.value_text, c.from_text, c.to_text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Locale::*;

    fn en(v: f64) -> String {
        format_number(v, English, true, 10)
    }

    #[test]
    fn integers_and_grouping() {
        assert_eq!(en(0.0), "0");
        assert_eq!(en(7.0), "7");
        assert_eq!(en(999.0), "999");
        assert_eq!(en(1000.0), "1,000");
        assert_eq!(en(1234567.0), "1,234,567");
        assert_eq!(en(-1234567.0), "-1,234,567");
        assert_eq!(format_number(1234567.0, English, false, 10), "1234567");
    }

    #[test]
    fn spanish_separators() {
        assert_eq!(
            format_number(1234567.891, Spanish, true, 10),
            "1.234.567,891"
        );
        assert_eq!(format_number(3.5, Spanish, true, 10), "3,5");
        assert_eq!(format_number(1234.5, English, true, 10), "1,234.5");
        assert_eq!(format_number(0.001, Spanish, true, 10), "0,001");
    }

    #[test]
    fn float_noise_is_rounded_away() {
        assert_eq!(en(0.1 + 0.2), "0.3");
        assert_eq!(en(1.0 / 3.0), "0.3333333333");
        assert_eq!(en(2.0f64.sqrt()), "1.4142135624");
        assert_eq!(en(100.0 * 1.1), "110");
    }

    #[test]
    fn precision_setting() {
        assert_eq!(format_number(1.0 / 3.0, English, true, 2), "0.33");
        assert_eq!(format_number(2.6, English, true, 0), "3");
        assert_eq!(
            format_number(1.0 / 3.0, English, true, 12),
            "0.333333333333"
        );
    }

    #[test]
    fn significant_digit_cap_for_big_numbers() {
        assert_eq!(en(123_456_789_012.345_67), "123,456,789,012.346");
    }

    #[test]
    fn scientific_for_extremes() {
        assert_eq!(en(1e20), "1e20");
        assert_eq!(en(1.5e-7), "1.5e-7");
        assert_eq!(format_number(1.5e-7, Spanish, true, 10), "1,5e-7");
        assert_eq!(en(-2.5e30), "-2.5e30");
    }

    #[test]
    fn no_negative_zero() {
        assert_eq!(format_number(-0.0004, English, true, 2), "0");
        assert_eq!(en(-0.0), "0");
    }

    fn lookup(k: &str) -> Option<SettingValue> {
        match k {
            "locale" => Some(SettingValue::Str("spanish".into())),
            "group_digits" => Some(SettingValue::Bool(false)),
            "result_only" => Some(SettingValue::Bool(true)),
            "angle_unit" => Some(SettingValue::Str("radians".into())),
            "precision" => Some(SettingValue::Int(99)),
            _ => None,
        }
    }

    #[test]
    fn settings_from_lookup() {
        let s = Settings::from_lookup(lookup, Lang::En);
        assert_eq!(s.locale, Spanish);
        assert!(!s.group_digits && s.result_only && s.radians);
        assert_eq!(s.precision, 12);
        assert_eq!(
            Settings::from_lookup(|_| None, Lang::En),
            Settings::default()
        );
        // wrong types are ignored
        let s = Settings::from_lookup(|_| Some(SettingValue::Int(1)), Lang::En);
        assert_eq!(s.locale, English);
        assert_eq!(s.precision, 1);
    }

    #[test]
    fn auto_number_format_follows_the_ui_language() {
        let auto = |k: &str| (k == "locale").then(|| SettingValue::Str("auto".into()));
        assert_eq!(Settings::from_lookup(auto, Lang::Es).locale, Spanish);
        assert_eq!(Settings::from_lookup(auto, Lang::En).locale, English);
        // no value at all behaves like auto
        assert_eq!(Settings::from_lookup(|_| None, Lang::Es).locale, Spanish);
        // an explicit choice wins over the UI language
        let eng = |k: &str| (k == "locale").then(|| SettingValue::Str("english".into()));
        assert_eq!(Settings::from_lookup(eng, Lang::Es).locale, English);
        let spa = |k: &str| (k == "locale").then(|| SettingValue::Str("spanish".into()));
        assert_eq!(Settings::from_lookup(spa, Lang::En).locale, Spanish);
    }

    #[test]
    fn trailing_space() {
        let s = Settings::default();
        assert_eq!(finish("2+2 = 4".into(), &s), "2+2 = 4 ");
        let off = Settings {
            trailing_space: false,
            ..s
        };
        assert_eq!(finish("2+2 = 4".into(), &off), "2+2 = 4");
        let get = |k: &str| (k == "trailing_space").then_some(SettingValue::Bool(false));
        assert!(!Settings::from_lookup(get, Lang::En).trailing_space);
    }

    #[test]
    fn errors_follow_the_ui_language() {
        let es = Settings {
            lang: Lang::Es,
            ..Settings::default()
        };
        assert_eq!(run_calc("1/0", &es).unwrap_err(), "división entre cero");
        assert_eq!(run_calc("", &es).unwrap_err(), "nada que calcular");
        assert_eq!(
            run_conv("5 km kg", &es).unwrap_err(),
            "no se puede convertir km a kg"
        );
        assert_eq!(
            run_conv("5 xyz km", &es).unwrap_err(),
            "unidad desconocida 'xyz'"
        );
        assert_eq!(
            run_calc("sqrt(-1)", &es).unwrap_err(),
            "raíz cuadrada de un número negativo"
        );
    }

    #[test]
    fn message_math_only_when_it_fits_cleanly() {
        let s = Settings::default();
        assert_eq!(run_message("2 + 2 =", &s).unwrap(), "2 + 2 = 4");
        assert_eq!(run_message("15% of 230", &s).unwrap(), "15% of 230 = 34.5");
        assert_eq!(run_message("(3+4)*2?", &s).unwrap(), "(3+4)*2 = 14");
        assert_eq!(run_message("1000 / 8", &s).unwrap(), "1000 / 8 = 125");
        for no in [
            "hello world",
            "42",
            "08/12/2026",
            "2026-12-08",
            "555-1234",
            "v1.2.3",
            "10:30",
            "10/2",
            "see you at 5 * ok",
            "I paid 5 for 3 things",
            "",
        ] {
            assert!(run_message(no, &s).is_err(), "{no:?}");
            assert_eq!(
                run_message(no, &s).unwrap_err(),
                "No clear math expression in this message"
            );
        }
        let es = Settings {
            lang: Lang::Es,
            ..s
        };
        assert!(run_message("hola", &es).unwrap_err().starts_with("No hay"));
    }

    #[test]
    fn calc_inserts_expression_and_result() {
        let s = Settings::default();
        assert_eq!(run_calc("2+3*4", &s).unwrap(), "2+3*4 = 14");
        assert_eq!(run_calc("  2 +   3 ", &s).unwrap(), "2 + 3 = 5");
        assert_eq!(run_calc("1000*1000", &s).unwrap(), "1000*1000 = 1,000,000");
        assert_eq!(run_calc("15% of 230", &s).unwrap(), "15% of 230 = 34.5");
    }

    #[test]
    fn calc_result_only_and_spanish() {
        let s = Settings {
            result_only: true,
            locale: Spanish,
            ..Settings::default()
        };
        assert_eq!(run_calc("3,5*1000", &s).unwrap(), "3.500");
        assert_eq!(run_calc("7/2", &s).unwrap(), "3,5");
    }

    #[test]
    fn calc_errors_are_messages() {
        let s = Settings::default();
        assert_eq!(run_calc("1/0", &s).unwrap_err(), "division by zero");
        assert_eq!(run_calc("", &s).unwrap_err(), "nothing to calculate");
        assert!(run_calc("foo", &s).unwrap_err().contains("unknown name"));
    }

    #[test]
    fn calc_radians_setting_reaches_the_parser() {
        let s = Settings {
            radians: true,
            result_only: true,
            ..Settings::default()
        };
        assert_eq!(run_calc("sin(pi/2)", &s).unwrap(), "1");
        let d = Settings {
            result_only: true,
            ..Settings::default()
        };
        assert_eq!(run_calc("sin(90)", &d).unwrap(), "1");
    }

    #[test]
    fn conv_inserts_with_typed_units() {
        let s = Settings::default();
        assert_eq!(run_conv("5 mi km", &s).unwrap(), "5 mi = 8.04672 km");
        assert_eq!(run_conv("70 f c", &s).unwrap(), "70 f = 21.1111111111 c");
        assert_eq!(run_conv("1 GiB MB", &s).unwrap(), "1 GiB = 1,073.741824 MB");
    }

    #[test]
    fn conv_result_only() {
        let s = Settings {
            result_only: true,
            ..Settings::default()
        };
        assert_eq!(run_conv("5 mi to km", &s).unwrap(), "8.04672 km");
    }

    #[test]
    fn conv_errors_are_messages() {
        let s = Settings::default();
        assert_eq!(
            run_conv("5 km kg", &s).unwrap_err(),
            "can't convert km to kg"
        );
        assert_eq!(run_conv("5 xyz km", &s).unwrap_err(), "unknown unit 'xyz'");
    }
}
