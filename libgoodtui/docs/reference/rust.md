# Rust API reference

```rust
use goodtui::{Tui, Menu, Flow, Color, Part};
```

For the rustdoc version, run `cargo doc --open` in `rust/`.

## Tui

```rust
pub struct Tui { /* not Send */ }
```

A handle to the terminal UI. Only one can exist at a time. Dropping it restores the terminal, and so does a panic: the terminal is restored before the panic message is printed.

### Tui::new

```rust
pub fn new(backtitle: &str) -> Result<Tui, Error>
```

Starts the UI. `backtitle` is shown in the top-left corner (`""` for none). Returns an `Err` if there is no usable terminal or if a `Tui` already exists.

### Settings

```rust
pub fn backtitle(&self, text: &str)
pub fn color(&self, part: Part, fg: Color, bg: Color)
pub fn buttons(&self, ok: &str, cancel: &str) -> &Self
```

`buttons` renames the buttons of the **next dialog only**, and returns `&self` so you can chain:
`ui.buttons("Select", "Finish").menu(...)`.

### Dialogs

```rust
pub fn msgbox(&self, title: &str, text: &str)
pub fn yesno(&self, title: &str, text: &str) -> bool
pub fn live(&self, title: &str, ms: u32, update: impl FnMut() -> Option<String>) -> Option<bool>
pub fn suspend<R>(&self, f: impl FnOnce() -> R) -> R
pub fn menu<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str,
                                          rows: &[(T, D)], selected: usize) -> Option<usize>
pub fn radiolist<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str,
                                               rows: &[(T, D)], selected: usize) -> Option<usize>
pub fn checklist<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str,
                                               rows: &[(T, D, bool)]) -> Option<Vec<usize>>
pub fn input(&self, title: &str, text: &str, default: &str) -> Option<String>
pub fn password(&self, title: &str, text: &str) -> Option<String>
pub fn textbox(&self, title: &str, text: &str)
pub fn gauge(&self, title: &str, text: &str, percent: u8)
pub fn infobox(&self, title: &str, text: &str)
```

| Method | Returns |
|---|---|
| `yesno` | `true` for Yes, `false` for No or Esc |
| `live` | `Some(true)` for Ok, `Some(false)` for Cancel or Esc, `None` if `update` returned `None` |
| `suspend` | whatever the closure returns; the terminal is free for other programs while it runs |
| `menu`, `radiolist` | `Some(index)`, or `None` if cancelled (or if there are no rows) |
| `checklist` | `Some(indices of the checked rows)`, or `None` |
| `input`, `password` | `Some(text)`, or `None`. The maximum length is 4095 bytes (or the length of `default`) |
| `gauge`, `infobox` | draw and return immediately |

Rows are `(tag, description)` tuples of anything that is `AsRef<str>`, such as `&str` or `String`. Interior NUL characters are removed.

## Menu

```rust
pub struct Menu<'a>
```

A menu whose rows run closures.

```rust
pub fn new(title: &str) -> Self                                 // buttons <Select>/<Back>
pub fn text(self, text: &str) -> Self                            // text above the rows
pub fn buttons(self, ok: &str, cancel: &str) -> Self
pub fn item<R: Into<Flow>>(self, tag: &str, desc: &str,
                           action: impl FnMut(&Tui) -> R + 'a) -> Self
pub fn submenu(self, tag: &str, desc: &str, sub: Menu<'a>) -> Self
pub fn run(&mut self, ui: &Tui)
```

`run` shows the menu until the user presses the cancel button or Esc, or until an action returns `Flow::Back`. Closures can borrow local variables for the lifetime `'a`. Use `Cell` or `RefCell` to change shared state.

## Flow

```rust
pub enum Flow { Stay, Back }
```

What a menu action returns. `()` converts to `Flow::Stay`.

## Part

```rust
pub enum Part { Root, Window, Border, Shadow, Title, Selected, Button, ButtonActive, Entry, Gauge }
```

See [Theming](../guide/theming.md).

## Color

```rust
pub enum Color {
    Black, Red, Green, Yellow, Blue, Magenta, Cyan, White,
    BrightBlack, BrightRed, BrightGreen, BrightYellow,
    BrightBlue, BrightMagenta, BrightCyan, BrightWhite,
}
```

## Error

```rust
pub struct Error(/* message */);
```

Returned by `Tui::new`. It implements `Display` and `std::error::Error`.

## Building

`build.rs` compiles `csrc/goodtui.c` with `$CC` (default `cc`), archives it with `$AR`, and links the libraries that `pkg-config ncursesw` reports (falling back to `-lncursesw`).
