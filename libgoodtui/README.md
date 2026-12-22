# libgoodtui

Terminal dialogs that look like `raspi-config` (blue background, grey box with a shadow, red highlight, `<Select>`/`<Finish>` buttons), for **C, Python and Rust**. It's meant for small tools where you want a good UI in a few lines.

* **Small:** one C file of about 600 lines. The only dependency is ncursesw. `libgoodtui.so` is about 30 KB. The Python and Rust bindings need no other packages.
* **For humans:** you never give a size. Every dialog sizes and centers itself, wraps text, scrolls long content and redraws when the terminal is resized. Curses starts with the first dialog, and the terminal is restored when your program exits, when there's an uncaught exception or panic, or when you press Ctrl-C.
* **UTF‑8** works everywhere, including in text input.
* Dialogs draw on `/dev/tty`, so `result=$(./mytool)` still works.

## Documentation

Full HTML docs with tutorials for each language, recipes, a widget gallery and API references live in `docs/` (MkDocs with the Read the Docs theme):

```sh
pip install -r docs/requirements.txt
make docs-serve     # http://127.0.0.1:8000, or `make docs` for build/site/
```

The repository includes `.readthedocs.yaml`, so it can be imported on readthedocs.org as it is.

## Widgets

| Dialog      | C              | Python          | Rust            | Returns                     |
|-------------|----------------|-----------------|-----------------|-----------------------------|
| Message     | `gt_msgbox`    | `msgbox`        | `msgbox`        | –                           |
| Yes/No      | `gt_yesno`     | `yesno`         | `yesno`         | bool                        |
| Menu        | `gt_menu`      | `menu`          | `menu`          | index (C/Rust) / tag (Py)   |
| Radio list  | `gt_radiolist` | `radiolist`     | `radiolist`     | index / tag                 |
| Check list  | `gt_checklist` | `checklist`     | `checklist`     | checked indices / tags      |
| Text input  | `gt_input`     | `input`         | `input`         | string                      |
| Password    | `gt_password`  | `password`      | `password`      | string                      |
| Live text   | `gt_live`      | `live`          | `live`          | button, or closed by callback |
| Text viewer | `gt_textbox`   | `textbox`       | `textbox`       | –                           |
| Progress    | `gt_gauge`     | `gauge`, `progress` | `gauge`     | – (doesn't wait for input)  |
| Info        | `gt_infobox`   | `infobox`       | `infobox`       | – (doesn't wait for input)  |

Cancel and Esc give `-1` / `0` in C, `None` in Python and `None` in Rust.
Button labels can be changed for a single dialog (`gt_buttons("Select", "Finish")`, `ok=`/`cancel=` in Python, `ui.buttons(..)` in Rust). Colours can be changed with `gt_color` / `color`.

**Keys:** arrows / PgUp / PgDn / Home / End move · Tab switches between the list and the buttons · Enter confirms · Esc cancels · Space toggles · typing a letter jumps to the next row whose tag starts with it.

## Build

Needs a C compiler and the ncursesw development package (`libncurses-dev` on Debian/Raspberry Pi OS, `ncurses` on Arch).

```sh
make            # build/libgoodtui.so and build/libgoodtui.a
make examples   # build/demo
make python     # copy the .so into python/goodtui/
sudo make install   # header and libraries into /usr/local
```

## C

```c
#include <goodtui.h>

gt_item items[] = { {"1 Network", "Configure the network"},
                    {"2 Display", "Configure the display"} };
gt_buttons("Select", "Finish");
int i = gt_menu("My Tool", NULL, items, 2, 0);     /* -1 = Finish/Esc */

char name[64] = "goodbox";
if (gt_input("Hostname", "New hostname:", name, sizeof name))
    gt_msgbox("Hostname", name);
gt_end();
```
Link with `-lgoodtui -lncursesw`. See `c/examples/demo.c`.

## Python

```python
import goodtui as ui

app = ui.App("My Configuration Tool", backtitle="mybox v1.0")

@app.action("1 Hostname", "Set the name of this computer")
def hostname():
    name = ui.input("New hostname:", title="Hostname", default="goodbox")
    if name:
        ui.msgbox(f"Hostname set to {name}")

display = app.submenu("2 Display", "Display settings")

@display.action("D1 Blanking", "Enable/disable screen blanking")
def blanking():
    ui.yesno("Enable screen blanking?")

app.run()
```
Items can be given as `{tag: desc}`, `[(tag, desc)]`, `[(tag, desc, checked)]` or `[tag]`. `for x in ui.progress(seq, "Working..."):` shows a gauge while you loop. An action can `return ui.BACK` to close its menu.
To use it, run `make python` and put `python/` on your path, or `pip install .` after `make python`. The library is found next to the package, in `build/`, through `$GOODTUI_LIB`, or in the system library path. See `python/examples/demo.py`.

## Rust

```rust
use goodtui::{Menu, Tui};

let ui = Tui::new("mybox v1.0")?;
Menu::new("My Configuration Tool")
    .buttons("Select", "Finish")
    .item("1 Hostname", "Set the name of this computer", |ui| {
        if let Some(name) = ui.input("Hostname", "New hostname:", "goodbox") {
            ui.msgbox("Hostname", &format!("Set to {name}"));
        }
    })
    .submenu("2 Display", "Display settings",
        Menu::new("Display").item("D1 Blanking", "Screen blanking", |ui| {
            ui.yesno("Blanking", "Enable screen blanking?");
        }))
    .run(&ui);
```
`goodtui = { path = "rust" }`. The crate has no dependencies: `build.rs` compiles the bundled C file (`rust/csrc`, a symlink to `c/`). Run `cargo run --example demo` inside `rust/`.

## Notes

* Don't `print()` while dialogs are on screen. Print after `end()` / `gt_end()` or after `App.run()` returns, or after dropping the Rust `Tui`.
* Only call it from one thread (curses is process-global).
* If needed, `gt_init` sets `LC_CTYPE` from the environment so that UTF‑8 works.
