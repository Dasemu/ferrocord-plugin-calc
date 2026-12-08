//! UI language for toasts (English by default, Spanish from `LoadInfo.locale`).

/// Language of the messages shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Es,
}

impl Lang {
    /// From the host's `LoadInfo.locale` (`"en"`, `"es"`; empty from older hosts).
    pub fn from_locale(locale: &str) -> Self {
        if locale.trim().to_ascii_lowercase().starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }

    /// Picks the text for this language.
    pub fn pick<'a>(self, en: &'a str, es: &'a str) -> &'a str {
        match self {
            Self::En => en,
            Self::Es => es,
        }
    }
}

/// Translates one of the evaluator's English messages (fixed texts and the
/// few with a quoted name). Unknown text is returned unchanged.
pub fn translate(msg: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return msg.to_owned();
    }
    const FIXED: &[(&str, &str)] = &[
        (
            "'of' needs a percentage before it (15% of 230)",
            "'de' necesita un porcentaje antes (15% de 230)",
        ),
        (
            "a negative number has no real fractional power",
            "un número negativo no tiene potencia fraccionaria real",
        ),
        (
            "the expression ends too early",
            "la expresión termina antes de tiempo",
        ),
        ("unexpected ')'", "')' inesperado"),
        ("unexpected sign", "signo inesperado"),
        (
            "an operator is missing its left value",
            "a un operador le falta el valor de la izquierda",
        ),
        ("missing ')'", "falta ')'"),
        (
            "sqrt of a negative number",
            "raíz cuadrada de un número negativo",
        ),
        ("tan is undefined there", "la tangente no está definida ahí"),
        (
            "unexpected number (is an operator missing?)",
            "número inesperado (¿falta un operador?)",
        ),
        ("unexpected symbol", "símbolo inesperado"),
    ];
    if let Some((_, es)) = FIXED.iter().find(|(en, _)| *en == msg) {
        return (*es).to_owned();
    }
    if let Some(x) = msg
        .strip_prefix("unexpected '")
        .and_then(|r| r.strip_suffix('\''))
    {
        return format!("'{x}' inesperado");
    }
    if let Some(x) = msg
        .strip_prefix("invalid number '")
        .and_then(|r| r.strip_suffix('\''))
    {
        return format!("número no válido '{x}'");
    }
    if let Some(name) = msg
        .strip_prefix('\'')
        .and_then(|r| r.split_once("' needs parentheses: "))
        .map(|(n, _)| n)
    {
        return format!("'{name}' necesita paréntesis: {name}(x)");
    }
    if let Some(name) = msg.strip_suffix(" needs a positive number") {
        return format!("{name} necesita un número positivo");
    }
    msg.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        assert_eq!(Lang::from_locale("es"), Lang::Es);
        assert_eq!(Lang::from_locale("es-ES"), Lang::Es);
        assert_eq!(Lang::from_locale("en"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
        assert_eq!(Lang::from_locale("fr"), Lang::En);
    }

    #[test]
    fn dynamic_messages() {
        assert_eq!(translate("unexpected 'x'", Lang::Es), "'x' inesperado");
        assert_eq!(translate("unexpected 'x'", Lang::En), "unexpected 'x'");
        assert_eq!(
            translate("'sin' needs parentheses: sin(x)", Lang::Es),
            "'sin' necesita paréntesis: sin(x)"
        );
        assert_eq!(
            translate("ln needs a positive number", Lang::Es),
            "ln necesita un número positivo"
        );
    }
}
