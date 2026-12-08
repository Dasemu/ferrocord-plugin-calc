# Calculator & Converter for Ferrocord

A [Ferrocord](https://github.com/FerroApps/Ferrocord) plugin with two local commands that put the answer
into your message box. It never sends anything by itself: you read the result and press Enter.

- `/calc <expression>` inserts `<expression> = <result>`.
- `/conv <value> <unit> [to|a|in] <unit>` inserts `<value> <unit> = <result> <unit>`.

Requires **Ferrocord 0.23.0 or newer**.

Right-click a message with text and choose **Calculate** to evaluate it when it is clearly a math
expression (`15% of 230`, `(3+4)*2 =`); dates, phone numbers and ordinary prose are skipped with a toast.
The answer goes to your message box, never into the chat.

Errors (division by zero, unknown unit, `can't convert km to kg`, ...) show a toast, in Spanish or English
following the app language, and insert nothing. The inserted text ends with a space so you can keep typing.
No network, no storage, no files.

## `/calc`

Operators `+ - * / ^ %`, parentheses, unary minus, constants `pi` and `e`, and the functions
`sqrt` (`raiz`), `abs`, `round`, `floor`, `ceil`, `ln`, `log` (base 10), `sin`, `cos`, `tan`.

| Input | Result |
|---|---|
| `/calc 2+3*4` | `2+3*4 = 14` |
| `/calc 2^3^2` | `2^3^2 = 512` (right associative; `-2^2` is `-4`) |
| `/calc 7 % 3` | `7 % 3 = 1` (modulo when a value follows the `%`) |
| `/calc 15% of 230` | `15% of 230 = 34.5` (`de` works too) |
| `/calc 230 + 15%` | `230 + 15% = 264.5` (percent of the left side; also `-`) |
| `/calc sin(30)` | `sin(30) = 0.5` (degrees by default) |
| `/calc 3,5 * 2` | `3,5 * 2 = 7` |

Both `.` and `,` are accepted as the decimal separator, so there is no thousands separator in the
input. The evaluator is a small recursive-descent parser (no `eval`), limited to 500 characters and a
bounded nesting depth, in `f64`.

## `/conv`

`/conv 5 mi km`, `/conv 70 f c`, `/conv 3.5 kg lb`, `/conv 2 horas min`, `/conv 100 km/h to mph`,
`/conv 5 in cm` (`in` is inches there; it is a separator only between two units).

Categories: length, mass, temperature, volume, speed, area, data, time, pressure. Aliases in English
and Spanish (`miles`, `millas`, `kilos`, `libras`, `litros`, `grados celsius`, `pulgadas`, ...), with or
without accents; `m2`/`m²`/`sq ft`/`square meters`, `km/h`/`kph`, `fl oz` and similar work. Notes:

- Data: `kB`/`KB`/`MB`/`GB` are SI (1000-based), `KiB`/`MiB`/`GiB` are 1024-based. Matching is
  case-insensitive, so write bits as `bit`, `kbit`, `Mbit`.
- Time: a month is 30.4375 days and a year 365.25 days.
- Volume and mass use US customary units (`gal`, `cup`, `oz`, short `ton`); `imp gal` is imperial.
- A bare `grados` / `degrees` means Celsius.
- **No currency conversion**: it needs live exchange rates, and this plugin has no network access.

## Settings

| Setting | Default | |
|---|---|---|
| Number format | auto | Output separators: `auto` follows the app language, or force `1,234.5` (english) / `1.234,5` (spanish) |
| Trailing space | on | End the inserted text with a space |
| Group thousands | on | `1,234,567` vs `1234567` |
| Insert only the result | off | `8.04672 km` instead of `5 mi = 8.04672 km` |
| Angles for sin, cos, tan | degrees | or radians |
| Decimal places | 10 | at most this many, trailing zeros are dropped; huge/tiny values use `1.5e-7` |

## Permissions

| Permission | Why |
|---|---|
| `composer` | insert the result into the message box (only when you run the command or the menu action) |

Nothing else: no `send_messages`, no `read_messages`, no network, no storage.

## Install

Download `calc-<version>.ferroplug` (and its `.sha256`) from the
[Releases](../../releases) page, then in Ferrocord open User Settings, Plugins, Install from file, and
enable it. You can also pick it from the in-app Browse catalog when it is listed. Without the file
picker, copy the `.ferroplug` into Ferrocord's plugins folder and use Reload plugins.

## Build

```sh
rustup target add wasm32-unknown-unknown
./build.sh          # dist/calc-<version>.ferroplug + .sha256
cargo test          # unit tests; tests/wasm.rs loads the built module with wasmi
```

The `.ferroplug` is a zip of `plugin.toml`, `plugin.wasm` and this README.

## Notes

Ferrocord is an unofficial client and third-party clients violate Discord's Terms of Service; see
Ferrocord's README. This plugin only edits your own draft.

MIT licensed.
