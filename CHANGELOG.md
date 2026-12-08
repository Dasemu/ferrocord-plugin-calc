# Changelog

## 1.1.0

Requires Ferrocord 0.23.0 or newer (new manifest keys: action `when`).

- Number format has a new default, `auto`: it follows the app language (Spanish `1.234,5`, otherwise
  `1,234.5`). `english` / `spanish` still force a format; a choice you saved earlier is kept.
- Results end with a trailing space so you can keep typing (setting "Trailing space", on by default).
- Error toasts are shown in Spanish or English, following the app language.
- New message menu action "Calculate" (only on messages with text): evaluates the message when it is
  clearly a math expression (`15% of 230`, `(3+4)*2 =`), never dates, phone numbers or prose, and puts
  the result in the message box.

## 1.0.0

- `/calc`: recursive-descent calculator with percentages, modulo, functions, degrees/radians.
- `/conv`: unit converter for length, mass, temperature, volume, speed, area, data, time, pressure.
- English and Spanish aliases; `.` and `,` decimal input; locale-aware output.
