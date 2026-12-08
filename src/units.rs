//! Unit conversion: length, mass, temperature, volume, speed, area, data,
//! time and pressure, with English and Spanish aliases.
//!
//! Every unit is `factor` base units of its category (metre, kilogram,
//! litre, metre per second, square metre, byte, second, pascal).
//! Temperature goes through kelvin with its own formulas.

use std::fmt;

use crate::expr::{number_len, parse_number};
use crate::lang::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Length,
    Mass,
    Temperature,
    Volume,
    Speed,
    Area,
    Data,
    Time,
    Pressure,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Self::Length => "length",
            Self::Mass => "mass",
            Self::Temperature => "temperature",
            Self::Volume => "volume",
            Self::Speed => "speed",
            Self::Area => "area",
            Self::Data => "data",
            Self::Time => "time",
            Self::Pressure => "pressure",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub cat: Category,
    /// Base units per unit (for temperature: 0 = Celsius, 1 = Fahrenheit,
    /// 2 = Kelvin).
    pub factor: f64,
}

use Category::*;

/// `(aliases, category, factor)`. Aliases are normalized (see [`normalize`]):
/// lowercase, no accents, no dots, no `^`, single spaces.
const TABLE: &[(&[&str], Category, f64)] = &[
    // ---- length (m)
    (
        &["m", "meter", "meters", "metre", "metres", "metro", "metros"],
        Length,
        1.0,
    ),
    (
        &[
            "km",
            "kilometer",
            "kilometers",
            "kilometre",
            "kilometres",
            "kilometro",
            "kilometros",
        ],
        Length,
        1000.0,
    ),
    (
        &[
            "cm",
            "centimeter",
            "centimeters",
            "centimetre",
            "centimetres",
            "centimetro",
            "centimetros",
        ],
        Length,
        0.01,
    ),
    (
        &[
            "mm",
            "millimeter",
            "millimeters",
            "millimetre",
            "millimetres",
            "milimetro",
            "milimetros",
        ],
        Length,
        0.001,
    ),
    (
        &[
            "um",
            "micron",
            "microns",
            "micrometer",
            "micrometers",
            "micrometro",
            "micrometros",
        ],
        Length,
        1e-6,
    ),
    (
        &["nm", "nanometer", "nanometers", "nanometro", "nanometros"],
        Length,
        1e-9,
    ),
    (
        &["mi", "mile", "miles", "milla", "millas"],
        Length,
        1609.344,
    ),
    (&["yd", "yard", "yards", "yarda", "yardas"], Length, 0.9144),
    (&["ft", "foot", "feet", "pie", "pies"], Length, 0.3048),
    (
        &["in", "inch", "inches", "pulgada", "pulgadas"],
        Length,
        0.0254,
    ),
    (
        &[
            "nmi",
            "nautical mile",
            "nautical miles",
            "milla nautica",
            "millas nauticas",
        ],
        Length,
        1852.0,
    ),
    // ---- mass (kg)
    (
        &[
            "kg",
            "kilo",
            "kilos",
            "kilogram",
            "kilograms",
            "kilogramo",
            "kilogramos",
        ],
        Mass,
        1.0,
    ),
    (
        &["g", "gr", "gram", "grams", "gramo", "gramos"],
        Mass,
        0.001,
    ),
    (
        &["mg", "milligram", "milligrams", "miligramo", "miligramos"],
        Mass,
        1e-6,
    ),
    (
        &[
            "ug",
            "mcg",
            "microgram",
            "micrograms",
            "microgramo",
            "microgramos",
        ],
        Mass,
        1e-9,
    ),
    (
        &[
            "t",
            "tonne",
            "tonnes",
            "metric ton",
            "metric tons",
            "tonelada",
            "toneladas",
        ],
        Mass,
        1000.0,
    ),
    (
        &["lb", "lbs", "pound", "pounds", "libra", "libras"],
        Mass,
        0.453_592_37,
    ),
    (
        &["oz", "ounce", "ounces", "onza", "onzas"],
        Mass,
        0.028_349_523_125,
    ),
    (&["st", "stone", "stones"], Mass, 6.350_293_18),
    (
        &["ton", "tons", "short ton", "short tons"],
        Mass,
        907.184_74,
    ),
    // ---- temperature (special)
    (
        &[
            "c",
            "celsius",
            "centigrade",
            "centigrados",
            "grados",
            "grado",
            "degrees",
            "degree",
            "deg",
            "degrees celsius",
            "degree celsius",
            "deg c",
            "grados celsius",
            "grado celsius",
            "grados centigrados",
            "grado centigrado",
            "grados c",
        ],
        Temperature,
        0.0,
    ),
    (
        &[
            "f",
            "fahrenheit",
            "degrees fahrenheit",
            "degree fahrenheit",
            "deg f",
            "grados fahrenheit",
            "grado fahrenheit",
            "grados f",
        ],
        Temperature,
        1.0,
    ),
    (
        &[
            "k",
            "kelvin",
            "kelvins",
            "degrees kelvin",
            "grados kelvin",
            "deg k",
            "grados k",
        ],
        Temperature,
        2.0,
    ),
    // ---- volume (L)
    (
        &[
            "l", "lt", "liter", "liters", "litre", "litres", "litro", "litros",
        ],
        Volume,
        1.0,
    ),
    (
        &[
            "ml",
            "milliliter",
            "milliliters",
            "millilitre",
            "millilitres",
            "mililitro",
            "mililitros",
        ],
        Volume,
        0.001,
    ),
    (
        &[
            "cl",
            "centiliter",
            "centiliters",
            "centilitro",
            "centilitros",
        ],
        Volume,
        0.01,
    ),
    (
        &["dl", "deciliter", "deciliters", "decilitro", "decilitros"],
        Volume,
        0.1,
    ),
    (
        &[
            "m3",
            "cubic meter",
            "cubic meters",
            "cubic metre",
            "cubic metres",
            "metro cubico",
            "metros cubicos",
        ],
        Volume,
        1000.0,
    ),
    (
        &[
            "cm3",
            "cc",
            "cubic centimeter",
            "cubic centimeters",
            "centimetro cubico",
            "centimetros cubicos",
        ],
        Volume,
        0.001,
    ),
    (
        &[
            "tsp",
            "teaspoon",
            "teaspoons",
            "cucharadita",
            "cucharaditas",
        ],
        Volume,
        0.004_928_921_593_75,
    ),
    (
        &[
            "tbsp",
            "tablespoon",
            "tablespoons",
            "cucharada",
            "cucharadas",
        ],
        Volume,
        0.014_786_764_781_25,
    ),
    (
        &[
            "floz",
            "fl oz",
            "fluid ounce",
            "fluid ounces",
            "onza liquida",
            "onzas liquidas",
        ],
        Volume,
        0.029_573_529_562_5,
    ),
    (&["cup", "cups", "taza", "tazas"], Volume, 0.236_588_236_5),
    (
        &["pt", "pint", "pints", "pinta", "pintas"],
        Volume,
        0.473_176_473,
    ),
    (&["qt", "quart", "quarts"], Volume, 0.946_352_946),
    (
        &["gal", "gallon", "gallons", "galon", "galones"],
        Volume,
        3.785_411_784,
    ),
    (
        &[
            "imp gal",
            "imperial gallon",
            "imperial gallons",
            "galon imperial",
            "galones imperiales",
        ],
        Volume,
        4.546_09,
    ),
    // ---- speed (m/s)
    (
        &[
            "m/s",
            "mps",
            "meters per second",
            "metres per second",
            "metros por segundo",
        ],
        Speed,
        1.0,
    ),
    (
        &[
            "km/h",
            "kmh",
            "kph",
            "kmph",
            "kilometers per hour",
            "kilometres per hour",
            "kilometros por hora",
        ],
        Speed,
        1.0 / 3.6,
    ),
    (
        &["mph", "mi/h", "miles per hour", "millas por hora"],
        Speed,
        0.447_04,
    ),
    (
        &["kn", "kt", "kts", "knot", "knots", "nudo", "nudos"],
        Speed,
        1852.0 / 3600.0,
    ),
    (
        &["ft/s", "fps", "feet per second", "pies por segundo"],
        Speed,
        0.3048,
    ),
    (&["mach"], Speed, 340.29),
    // ---- area (m2)
    (
        &[
            "m2",
            "sqm",
            "sq m",
            "square meter",
            "square meters",
            "square metre",
            "square metres",
            "metro cuadrado",
            "metros cuadrados",
        ],
        Area,
        1.0,
    ),
    (
        &[
            "km2",
            "sq km",
            "square kilometer",
            "square kilometers",
            "kilometro cuadrado",
            "kilometros cuadrados",
        ],
        Area,
        1e6,
    ),
    (
        &[
            "cm2",
            "sq cm",
            "square centimeter",
            "square centimeters",
            "centimetro cuadrado",
            "centimetros cuadrados",
        ],
        Area,
        1e-4,
    ),
    (
        &[
            "mm2",
            "sq mm",
            "square millimeter",
            "square millimeters",
            "milimetro cuadrado",
            "milimetros cuadrados",
        ],
        Area,
        1e-6,
    ),
    (
        &["ha", "hectare", "hectares", "hectarea", "hectareas"],
        Area,
        10_000.0,
    ),
    (&["acre", "acres"], Area, 4_046.856_422_4),
    (
        &[
            "ft2",
            "sq ft",
            "square foot",
            "square feet",
            "pie cuadrado",
            "pies cuadrados",
        ],
        Area,
        0.092_903_04,
    ),
    (
        &[
            "in2",
            "sq in",
            "square inch",
            "square inches",
            "pulgada cuadrada",
            "pulgadas cuadradas",
        ],
        Area,
        0.000_645_16,
    ),
    (
        &[
            "yd2",
            "sq yd",
            "square yard",
            "square yards",
            "yarda cuadrada",
            "yardas cuadradas",
        ],
        Area,
        0.836_127_36,
    ),
    (
        &[
            "mi2",
            "sq mi",
            "square mile",
            "square miles",
            "milla cuadrada",
            "millas cuadradas",
        ],
        Area,
        2_589_988.110_336,
    ),
    // ---- data (byte). kB/KB = 1000 B, KiB = 1024 B (matching is case-insensitive).
    (&["b", "byte", "bytes", "octeto", "octetos"], Data, 1.0),
    (&["bit", "bits"], Data, 0.125),
    (&["kb", "kilobyte", "kilobytes"], Data, 1e3),
    (&["mb", "megabyte", "megabytes"], Data, 1e6),
    (&["gb", "gigabyte", "gigabytes"], Data, 1e9),
    (&["tb", "terabyte", "terabytes"], Data, 1e12),
    (&["pb", "petabyte", "petabytes"], Data, 1e15),
    (&["kib", "kibibyte", "kibibytes"], Data, 1024.0),
    (&["mib", "mebibyte", "mebibytes"], Data, 1_048_576.0),
    (&["gib", "gibibyte", "gibibytes"], Data, 1_073_741_824.0),
    (&["tib", "tebibyte", "tebibytes"], Data, 1_099_511_627_776.0),
    (
        &["pib", "pebibyte", "pebibytes"],
        Data,
        1_125_899_906_842_624.0,
    ),
    (&["kbit", "kilobit", "kilobits"], Data, 125.0),
    (&["mbit", "megabit", "megabits"], Data, 125_000.0),
    (&["gbit", "gigabit", "gigabits"], Data, 125_000_000.0),
    (&["tbit", "terabit", "terabits"], Data, 125_000_000_000.0),
    // ---- time (s). A month is 30.4375 days, a year 365.25 days.
    (
        &[
            "s", "sec", "secs", "second", "seconds", "segundo", "segundos",
        ],
        Time,
        1.0,
    ),
    (
        &[
            "ms",
            "millisecond",
            "milliseconds",
            "milisegundo",
            "milisegundos",
        ],
        Time,
        0.001,
    ),
    (
        &[
            "us",
            "microsecond",
            "microseconds",
            "microsegundo",
            "microsegundos",
        ],
        Time,
        1e-6,
    ),
    (
        &[
            "ns",
            "nanosecond",
            "nanoseconds",
            "nanosegundo",
            "nanosegundos",
        ],
        Time,
        1e-9,
    ),
    (
        &["min", "mins", "minute", "minutes", "minuto", "minutos"],
        Time,
        60.0,
    ),
    (
        &["h", "hr", "hrs", "hour", "hours", "hora", "horas"],
        Time,
        3600.0,
    ),
    (&["d", "day", "days", "dia", "dias"], Time, 86_400.0),
    (
        &["w", "wk", "wks", "week", "weeks", "semana", "semanas"],
        Time,
        604_800.0,
    ),
    (
        &["mo", "month", "months", "mes", "meses"],
        Time,
        2_629_800.0,
    ),
    (
        &["y", "yr", "yrs", "year", "years", "ano", "anos"],
        Time,
        31_557_600.0,
    ),
    // ---- pressure (Pa)
    (&["pa", "pascal", "pascals"], Pressure, 1.0),
    (
        &["hpa", "hectopascal", "hectopascals", "hectopascales"],
        Pressure,
        100.0,
    ),
    (
        &["kpa", "kilopascal", "kilopascals", "kilopascales"],
        Pressure,
        1000.0,
    ),
    (
        &["mpa", "megapascal", "megapascals", "megapascales"],
        Pressure,
        1e6,
    ),
    (&["bar", "bars"], Pressure, 100_000.0),
    (
        &["mbar", "millibar", "millibars", "milibar", "milibares"],
        Pressure,
        100.0,
    ),
    (
        &[
            "atm",
            "atmosphere",
            "atmospheres",
            "atmosfera",
            "atmosferas",
        ],
        Pressure,
        101_325.0,
    ),
    (
        &["psi", "pound per square inch", "pounds per square inch"],
        Pressure,
        6_894.757_293_168,
    ),
    (&["mmhg", "torr"], Pressure, 133.322_368_421),
    (&["inhg"], Pressure, 3_386.388_640_341),
];

/// Lowercases, folds accents and symbols, drops dots and `^`, collapses
/// whitespace.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        for lc in c.to_lowercase() {
            match lc {
                '\u{e1}' | '\u{e0}' | '\u{e4}' | '\u{e2}' => out.push('a'),
                '\u{e9}' | '\u{e8}' | '\u{eb}' | '\u{ea}' => out.push('e'),
                '\u{ed}' | '\u{ec}' | '\u{ef}' | '\u{ee}' => out.push('i'),
                '\u{f3}' | '\u{f2}' | '\u{f6}' | '\u{f4}' => out.push('o'),
                '\u{fa}' | '\u{f9}' | '\u{fc}' | '\u{fb}' => out.push('u'),
                '\u{f1}' => out.push('n'),
                '\u{b5}' | '\u{3bc}' => out.push('u'),
                '\u{b2}' => out.push('2'),
                '\u{b3}' => out.push('3'),
                '\u{b0}' | '\u{ba}' | '.' | '^' => {}
                other => out.push(other),
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Finds a unit by any of its aliases.
pub fn lookup(name: &str) -> Option<Unit> {
    let n = normalize(name);
    if n.is_empty() {
        return None;
    }
    TABLE
        .iter()
        .find(|(aliases, _, _)| aliases.contains(&n.as_str()))
        .map(|&(_, cat, factor)| Unit { cat, factor })
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConvError {
    Usage,
    BadValue(String),
    UnknownUnit(String),
    Incompatible { from: String, to: String },
    BelowAbsoluteZero,
    NotFinite,
}

impl ConvError {
    /// The message for a toast, in the user's language.
    pub fn message(&self, lang: Lang) -> String {
        match (self, lang) {
            (Self::Usage, Lang::En) => {
                "usage: /conv <value> <unit> [to] <unit>, e.g. /conv 5 mi km".into()
            }
            (Self::Usage, Lang::Es) => {
                "uso: /conv <valor> <unidad> [a] <unidad>, p. ej. /conv 5 mi km".into()
            }
            (Self::BadValue(v), Lang::En) => {
                format!("'{v}' is not a number; usage: /conv 5 mi km")
            }
            (Self::BadValue(v), Lang::Es) => {
                format!("'{v}' no es un número; uso: /conv 5 mi km")
            }
            (Self::UnknownUnit(u), Lang::En) => format!("unknown unit '{u}'"),
            (Self::UnknownUnit(u), Lang::Es) => format!("unidad desconocida '{u}'"),
            (Self::Incompatible { from, to }, Lang::En) => {
                format!("can't convert {from} to {to}")
            }
            (Self::Incompatible { from, to }, Lang::Es) => {
                format!("no se puede convertir {from} a {to}")
            }
            (Self::BelowAbsoluteZero, l) => l
                .pick(
                    "that is below absolute zero",
                    "eso está por debajo del cero absoluto",
                )
                .into(),
            (Self::NotFinite, l) => l
                .pick(
                    "the result is too large or undefined",
                    "el resultado es demasiado grande o indefinido",
                )
                .into(),
        }
    }
}

impl fmt::Display for ConvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message(Lang::En))
    }
}

impl std::error::Error for ConvError {}

/// Converts `value` between two units of the same category.
pub fn convert(value: f64, from: Unit, to: Unit) -> Result<f64, ConvError> {
    let r = if from.cat == Temperature {
        let k = match from.factor as u8 {
            0 => value + 273.15,
            1 => (value - 32.0) * 5.0 / 9.0 + 273.15,
            _ => value,
        };
        if k < -1e-9 {
            return Err(ConvError::BelowAbsoluteZero);
        }
        match to.factor as u8 {
            0 => k - 273.15,
            1 => (k - 273.15) * 9.0 / 5.0 + 32.0,
            _ => k,
        }
    } else {
        value * from.factor / to.factor
    };
    if r.is_finite() {
        Ok(r)
    } else {
        Err(ConvError::NotFinite)
    }
}

/// A parsed and computed `/conv` request. The texts are what the user typed.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    pub value_text: String,
    pub from_text: String,
    pub to_text: String,
    pub value: f64,
    pub result: f64,
}

fn is_separator(w: &str) -> bool {
    matches!(w.to_lowercase().as_str(), "to" | "a" | "in" | "en" | "into")
}

/// Splits `words` into (from, to) unit texts. A separator word (`to`, `a`,
/// `in`, ...) is only a separator when both sides are known units, so
/// `5 in cm` still reads `in` as inches; units may have several words
/// (`fl oz`, `miles per hour`).
fn split_units(words: &[&str]) -> Result<(String, String, Unit, Unit), ConvError> {
    let n = words.len();
    let join = |r: std::ops::Range<usize>| words[r].join(" ");
    let mut candidates: Vec<(usize, usize, usize)> = Vec::new(); // left end, right start, right end
    for (i, w) in words.iter().enumerate().take(n.saturating_sub(1)).skip(1) {
        if is_separator(w) {
            candidates.push((i, i + 1, n));
        }
    }
    for k in 1..n {
        candidates.push((k, k, n));
    }
    for &(le, rs, re) in &candidates {
        let (l, r) = (join(0..le), join(rs..re));
        if let (Some(a), Some(b)) = (lookup(&l), lookup(&r)) {
            return Ok((l, r, a, b));
        }
    }
    // Report the first unknown name of the most natural reading.
    let &(le, rs, re) = &candidates[0];
    let (l, r) = (join(0..le), join(rs..re));
    if lookup(&l).is_none() {
        return Err(ConvError::UnknownUnit(l));
    }
    Err(ConvError::UnknownUnit(r))
}

/// Parses `<value> <unit> [to|a|in] <unit>` and converts.
pub fn run(args: &str) -> Result<Conversion, ConvError> {
    let args = args.trim();
    if args.is_empty() {
        return Err(ConvError::Usage);
    }
    let chars: Vec<char> = args.chars().collect();
    let sign = usize::from(matches!(chars[0], '-' | '+' | '\u{2212}'));
    let n = number_len(&chars[sign..]);
    if n == 0 {
        let first = args.split_whitespace().next().unwrap_or(args);
        return Err(ConvError::BadValue(first.to_owned()));
    }
    let num: String = chars[sign..sign + n].iter().collect();
    let Some(mut value) = parse_number(&num) else {
        return Err(ConvError::BadValue(num));
    };
    if chars[0] == '-' || chars[0] == '\u{2212}' {
        value = -value;
    }
    let value_text: String = chars[..sign + n].iter().collect();
    let rest: String = chars[sign + n..].iter().collect();
    let words: Vec<&str> = rest.split_whitespace().collect();
    if words.len() < 2 {
        return Err(ConvError::Usage);
    }
    let (from_text, to_text, from, to) = split_units(&words)?;
    if from.cat != to.cat {
        return Err(ConvError::Incompatible {
            from: from_text,
            to: to_text,
        });
    }
    let result = convert(value, from, to)?;
    Ok(Conversion {
        value_text,
        from_text,
        to_text,
        value,
        result,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(s: &str) -> f64 {
        run(s).unwrap().result
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * b.abs().max(1.0)
    }

    #[test]
    fn length() {
        assert!(near(conv("5 mi km"), 8.04672));
        assert!(near(conv("1 km m"), 1000.0));
        assert!(near(conv("12 in ft"), 1.0));
        assert!(near(conv("100 cm in"), 39.370_078_740_157_48));
        assert!(near(conv("3 ft yd"), 1.0));
        assert!(near(conv("1 nmi km"), 1.852));
    }

    #[test]
    fn mass() {
        assert!(near(conv("3.5 kg lb"), 7.716_179_176_3));
        assert!(near(conv("1 lb oz"), 16.0));
        assert!(near(conv("1000 g kg"), 1.0));
        assert!(near(conv("1 t kg"), 1000.0));
        assert!(near(conv("1 st lb"), 14.0));
    }

    #[test]
    fn temperature() {
        assert!(near(conv("70 f c"), 21.111_111_111_111_11));
        assert!(near(conv("100 c f"), 212.0));
        assert!(near(conv("0 c k"), 273.15));
        assert!(near(conv("-40 c f"), -40.0));
        assert!(near(conv("32 f k"), 273.15));
        assert!(near(conv("300 k c"), 26.85));
    }

    #[test]
    fn temperature_below_absolute_zero() {
        assert_eq!(run("-300 c f").unwrap_err(), ConvError::BelowAbsoluteZero);
        assert_eq!(run("-1 k c").unwrap_err(), ConvError::BelowAbsoluteZero);
    }

    #[test]
    fn volume() {
        assert!(near(conv("1 gal l"), 3.785_411_784));
        assert!(near(conv("500 ml l"), 0.5));
        assert!(near(conv("1 cup ml"), 236.588_236_5));
        assert!(near(conv("1 m3 l"), 1000.0));
        assert!(near(conv("1 tbsp tsp"), 3.0));
        assert!(near(conv("2 pt qt"), 1.0));
        assert!(near(conv("1 fl oz ml"), 29.573_529_562_5));
    }

    #[test]
    fn speed() {
        assert!(near(conv("100 km/h mph"), 62.137_119_223_733_4));
        assert!(near(conv("1 m/s km/h"), 3.6));
        assert!(near(conv("10 knots km/h"), 18.52));
        assert!(near(conv("60 mph kph"), 96.560_64));
        assert!(near(conv("1 mach m/s"), 340.29));
    }

    #[test]
    fn area() {
        assert!(near(conv("1 ha m2"), 10_000.0));
        assert!(near(conv("1 acre m2"), 4_046.856_422_4));
        assert!(near(conv("1 km2 ha"), 100.0));
        assert!(near(conv("10 sq ft m2"), 0.929_030_4));
        assert!(near(conv("1 mi2 km2"), 2.589_988_110_336));
    }

    #[test]
    fn data_si_and_binary() {
        assert!(near(conv("1 KB B"), 1000.0));
        assert!(near(conv("1 kB B"), 1000.0));
        assert!(near(conv("1 KiB B"), 1024.0));
        assert!(near(conv("1 MiB KiB"), 1024.0));
        assert!(near(conv("1 GB MB"), 1000.0));
        assert!(near(conv("1 GiB MiB"), 1024.0));
        assert!(near(conv("1 TB GB"), 1000.0));
        assert!(near(conv("8 bit B"), 1.0));
        assert!(near(conv("1 byte bits"), 8.0));
        assert!(near(conv("100 mbit MB"), 12.5));
        assert!(near(conv("1 GiB GB"), 1.073_741_824));
    }

    #[test]
    fn time() {
        assert!(near(conv("90 min h"), 1.5));
        assert!(near(conv("1 day h"), 24.0));
        assert!(near(conv("1 week days"), 7.0));
        assert!(near(conv("1 h s"), 3600.0));
        assert!(near(conv("2500 ms s"), 2.5));
        assert!(near(conv("1 year days"), 365.25));
        assert!(near(conv("1 mo d"), 30.4375));
    }

    #[test]
    fn pressure() {
        assert!(near(conv("1 atm pa"), 101_325.0));
        assert!(near(conv("1 bar kpa"), 100.0));
        assert!(near(conv("14.7 psi atm"), 1.000_275_669_475_150_2));
        assert!(near(conv("760 mmhg atm"), 1.000_000_0));
        assert!(near(conv("1013.25 hpa atm"), 1.0));
    }

    #[test]
    fn spanish_aliases() {
        assert!(near(conv("5 millas kilometros"), 8.04672));
        assert!(near(conv("2 kilos libras"), 4.409_245_243_7));
        assert!(near(conv("100 grados celsius fahrenheit"), 212.0));
        assert!(near(conv("70 grados f c"), 21.111_111_111_111_11));
        assert!(near(conv("0 grados c f"), 32.0));
        assert!(near(conv("3 litros mililitros"), 3000.0));
        assert!(near(conv("2 horas minutos"), 120.0));
        assert!(near(conv("1 kilómetro metros"), 1000.0));
        assert!(near(conv("1 pulgada cm"), 2.54));
        assert!(near(conv("1 hectárea metros cuadrados"), 10_000.0));
        assert!(near(conv("60 millas por hora km/h"), 96.560_64));
    }

    #[test]
    fn english_long_names() {
        assert!(near(conv("1 mile kilometers"), 1.609_344));
        assert!(near(conv("2 pounds ounces"), 32.0));
        assert!(near(conv("1 gallon liters"), 3.785_411_784));
        assert!(near(
            conv("60 miles per hour kilometers per hour"),
            96.560_64
        ));
    }

    #[test]
    fn separators_to_a_in() {
        assert!(near(conv("5 mi to km"), 8.04672));
        assert!(near(conv("5 mi a km"), 8.04672));
        assert!(near(conv("5 mi in km"), 8.04672));
        assert!(near(conv("5 millas en km"), 8.04672));
        assert!(near(conv("5 mi TO km"), 8.04672));
    }

    #[test]
    fn inch_is_not_eaten_as_separator() {
        assert!(near(conv("5 in cm"), 12.7));
        assert!(near(conv("5 cm in in"), 1.968_503_937_007_874));
        assert!(near(conv("10 in to cm"), 25.4));
    }

    #[test]
    fn value_forms() {
        assert!(near(conv("5km mi"), 3.106_855_961_185_9));
        assert!(near(conv("3,5 kg lb"), 7.716_179_176_3));
        assert!(near(conv("3.5kg to lb"), 7.716_179_176_3));
        assert!(near(conv("-10 c f"), 14.0));
        assert!(near(conv("1e3 m km"), 1.0));
        assert!(near(conv("  .5 km m "), 500.0));
        assert!(near(conv("70\u{b0}f \u{b0}c"), 21.111_111_111_111_11));
    }

    #[test]
    fn typed_text_is_kept_for_the_echo() {
        let c = run("3,5 KG to Lb").unwrap();
        assert_eq!(c.value_text, "3,5");
        assert_eq!(c.from_text, "KG");
        assert_eq!(c.to_text, "Lb");
    }

    #[test]
    fn incompatible_units() {
        let e = run("5 km kg").unwrap_err();
        assert_eq!(
            e,
            ConvError::Incompatible {
                from: "km".into(),
                to: "kg".into()
            }
        );
        assert_eq!(e.to_string(), "can't convert km to kg");
        assert_eq!(
            run("1 c m").unwrap_err().to_string(),
            "can't convert c to m"
        );
        assert!(matches!(
            run("1 mph kg"),
            Err(ConvError::Incompatible { .. })
        ));
    }

    #[test]
    fn unknown_units_and_bad_input() {
        assert_eq!(
            run("5 foo km").unwrap_err(),
            ConvError::UnknownUnit("foo".into())
        );
        assert_eq!(
            run("5 km bar2").unwrap_err(),
            ConvError::UnknownUnit("bar2".into())
        );
        assert_eq!(run("").unwrap_err(), ConvError::Usage);
        assert_eq!(run("5").unwrap_err(), ConvError::Usage);
        assert_eq!(run("5 km").unwrap_err(), ConvError::Usage);
        assert!(matches!(run("km mi"), Err(ConvError::BadValue(_))));
        assert!(matches!(run("1.2.3 km mi"), Err(ConvError::BadValue(_))));
    }

    #[test]
    fn same_unit_is_identity() {
        assert!(near(conv("7 km km"), 7.0));
        assert!(near(conv("21 c c"), 21.0));
    }

    #[test]
    fn overflow_is_an_error() {
        assert_eq!(run("1e308 pb bit").unwrap_err(), ConvError::NotFinite);
    }

    #[test]
    fn normalize_folds_accents_and_symbols() {
        assert_eq!(normalize("  Kil\u{f3}metros  "), "kilometros");
        assert_eq!(normalize("m\u{b2}"), "m2");
        assert_eq!(normalize("m^3"), "m3");
        assert_eq!(normalize("\u{b5}m"), "um");
        assert_eq!(normalize("Fl. Oz."), "fl oz");
        assert_eq!(normalize("\u{b0}C"), "c");
    }

    #[test]
    fn every_alias_is_unique_and_normalized() {
        let mut seen = std::collections::HashSet::new();
        for (aliases, _, _) in TABLE {
            for a in *aliases {
                assert_eq!(normalize(a), *a, "alias '{a}' is not normalized");
                assert!(seen.insert(*a), "alias '{a}' appears twice");
            }
        }
    }

    #[test]
    fn every_category_is_present() {
        let cats = [
            Length,
            Mass,
            Temperature,
            Volume,
            Speed,
            Area,
            Data,
            Time,
            Pressure,
        ];
        for c in cats {
            assert!(
                TABLE.iter().any(|(_, k, _)| *k == c),
                "no unit for {}",
                c.name()
            );
        }
    }
}
