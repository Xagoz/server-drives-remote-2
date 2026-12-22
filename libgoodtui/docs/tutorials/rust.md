# Tutorial: Rust

In this tutorial you'll build **boxconfig**, a small `raspi-config` style tool, using the `goodtui` crate. It covers dialogs, handling Cancel with `Option`, the `Menu` builder, sharing state between menu actions, and progress bars.

## 1. Set up a project

```sh
cargo new boxconfig
cd boxconfig
```

Add the crate to `Cargo.toml`. The crate has no dependencies, and its build script compiles the C core, so you only need a C compiler and the ncursesw development files (see [Installation](../install.md)).

```toml
[dependencies]
goodtui = { path = "/path/to/libgoodtui/rust" }
```

## 2. The `Tui` handle

Everything starts with a `Tui`:

```rust
use goodtui::Tui;

fn main() {
    let ui = Tui::new("boxconfig 1.0").expect("needs a terminal");
    ui.msgbox("Hello", "Hello from libgoodtui!");
}
```

`cargo run` shows a grey box on a blue background. The argument to `Tui::new` is the *back title* shown in the top-left corner. Pass `""` for none.

The handle does three things:

* **Restores the terminal when it's dropped**, including when your code panics. The panic message is printed after the terminal is back to normal, so you can read it.
* **Makes sure only one UI exists.** A second `Tui::new` returns an `Err` while the first is alive.
* **Stays on one thread.** `Tui` is not `Send`, so the compiler stops you from using curses from several threads.

## 3. Dialogs return `Option`s

Any dialog that can be cancelled returns an `Option`, and `None` means the user pressed Cancel or Esc. `let … else` handles that neatly:

```rust
let Some(name) = ui.input("Hostname", "Please enter a hostname", "goodbox") else {
    return; // cancelled
};
```

<!-- screen:input -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌───────────────┤ Hostname ├───────────────┐</span><span style="background:#0000aa">               </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Please enter a hostname</span><span style="color:#aaaaaa;background:#aaaaaa">                  </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ </span><span style="color:#ffffff;background:#0000aa">goodbox</span><span style="color:#aaaaaa;background:#0000aa">                                 </span><span style="color:#000000;background:#aaaaaa"> │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│        &lt;Ok&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                </span><span style="color:#000000;background:#aaaaaa">&lt;Cancel&gt;      │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└──────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">             </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                            </span><span style="background:#0000aa">              </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

The list dialogs take slices of tuples and return **indices**:

```rust
const MODES: [(&str, &str); 3] = [("1", "640x480"), ("2", "1280x720"), ("3", "1920x1080")];

match ui.radiolist("Resolution", "Choose a resolution:", &MODES, 2) {
    Some(i) => println!("picked {}", MODES[i].1),
    None => {}
}
```

<!-- screen:radiolist -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌──────┤ Resolution ├──────┐</span><span style="background:#0000aa">                       </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Choose a resolution:     │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│     ( ) 1  640x480       │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│     ( ) 2  1280x720      │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│     </span><span style="color:#ffffff;background:#aa0000">(*) 3  1920x1080</span><span style="color:#000000;background:#aaaaaa">     │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│    &lt;Ok&gt;        &lt;Cancel&gt;  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└──────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                     </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                            </span><span style="background:#0000aa">                      </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

The tuples can hold `&str` or `String` (anything that is `AsRef<str>`). Check lists take a third `bool` for the initial state, and return the indices of the checked rows:

```rust
let rows = [("ssh", "Secure shell server", true), ("vnc", "Remote desktop", false)];
if let Some(on) = ui.checklist("Services", "Space toggles, Enter confirms.", &rows) {
    // e.g. on == vec![0]
}
```

`yesno` returns a plain `bool` (Esc counts as "no"). `msgbox`, `textbox`, `gauge` and `infobox` return nothing.

## 4. Renaming buttons

`buttons()` renames the buttons of the **next dialog only**, and returns `&Tui` so you can chain:

```rust
let choice = ui.buttons("Select", "Finish").menu("Main", "", &items, 0);
```

## 5. The `Menu` builder

You could write the menu loop yourself with `ui.menu()`. `Menu` does it for you: each row runs a closure, the menu remembers the highlighted row, and it repeats until the user picks the cancel button.

```rust
use goodtui::{Menu, Tui};

let ui = Tui::new("boxconfig 1.0").unwrap();
Menu::new("Box Configuration Tool")
    .buttons("Select", "Finish")
    .item("1 Hostname", "Set the visible name for this box", |ui| {
        ui.input("Hostname", "Please enter a hostname", "goodbox");
    })
    .item("2 Reboot", "Restart the box", |ui| {
        ui.yesno("Reboot", "Reboot now?");
    })
    .run(&ui);
```

<!-- screen:menu -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">┌────────────────┤ Device Configuration Tool ├────────────────┐</span><span style="background:#0000aa">     </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│  1 System Options   Configure system settings</span><span style="color:#aaaaaa;background:#aaaaaa">               </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│  </span><span style="color:#ffffff;background:#aa0000">2 Display Options  Configure display settings            </span><span style="color:#000000;background:#aaaaaa">  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│  3 Services         Enable or disable services</span><span style="color:#aaaaaa;background:#aaaaaa">              </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│  4 Update           Update this tool to the latest version  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│  5 About            Information about this tool             │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│          &lt;Select&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                        </span><span style="color:#000000;background:#aaaaaa">&lt;Finish&gt;           │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#000000;background:#aaaaaa">└─────────────────────────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">    </span>
<span style="color:#aaaaaa;background:#0000aa">    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                                               </span><span style="background:#0000aa">    </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

The default buttons are `<Select>` / `<Back>`. A main menu usually renames them to `<Select>` / `<Finish>`, as above.

**Submenus** are menus too:

```rust
let display = Menu::new("Display")
    .item("D1 Resolution", "Set the screen resolution", |ui| { /* ... */ });

Menu::new("Box Configuration Tool")
    .submenu("3 Display", "Configure display settings", display)
    .run(&ui);
```

**Closing a menu from an action:** a closure can return `()` (the menu shows again) or a `Flow`. Returning `Flow::Back` closes the menu:

```rust
.item("5 Quit", "Leave without asking", |_| Flow::Back)
```

## 6. Sharing state between actions

Several closures often need to change the same settings. They can't all hold `&mut` at once, so put the state in a `RefCell` and borrow it briefly inside each closure:

```rust
use std::cell::RefCell;

let settings = RefCell::new(Settings { hostname: "goodbox".into(), /* ... */ });

Menu::new("Box Configuration Tool")
    .item("1 Hostname", "Set the visible name", |ui| {
        let current = settings.borrow().hostname.clone();
        if let Some(name) = ui.input("Hostname", "Please enter a hostname", &current) {
            settings.borrow_mut().hostname = name;
        }
    })
    .run(&ui);

println!("{:?}", settings.borrow()); // after the UI is gone
```

!!! tip
    Don't hold a `borrow()` while calling a dialog that runs another action that calls `borrow_mut()`. Clone the value you need first, as above.

For small values, `Cell<T>` is even simpler.

## 7. Progress

`gauge` and `infobox` draw and return immediately:

```rust
for p in (0..=100).step_by(2) {
    ui.gauge("Update", "Downloading updates...", p);
    do_some_work();
}
```

<!-- screen:gauge -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌─────────────────────┤ Update ├─────────────────────┐</span><span style="background:#0000aa">          </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Downloading the latest version...</span><span style="color:#aaaaaa;background:#aaaaaa">                  </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ </span><span style="color:#aaaaaa;background:#0000aa">                       </span><span style="color:#ffffff;background:#0000aa">62%     </span><span style="color:#aaaaaa;background:#000000">                   </span><span style="color:#000000;background:#aaaaaa"> │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">       </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└────────────────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">         </span>
<span style="color:#aaaaaa;background:#0000aa">        </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                                      </span><span style="background:#0000aa">         </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

## 8. Printing results

Don't print while the UI is up. Drop the `Tui` first:

```rust
drop(ui);
println!("done");
```

## The complete program

`src/main.rs`:

```rust
//! boxconfig: a tiny raspi-config style tool built with libgoodtui.
use goodtui::{Flow, Menu, Tui};
use std::cell::RefCell;
use std::{thread, time::Duration};

#[derive(Debug)]
struct Settings {
    hostname: String,
    services: Vec<usize>,
    resolution: usize,
    blanking: bool,
}

const SERVICES: [(&str, &str); 4] = [
    ("ssh", "Secure shell server"),
    ("vnc", "Remote desktop"),
    ("spi", "SPI interface"),
    ("i2c", "I2C interface"),
];
const MODES: [(&str, &str); 3] = [("1", "640x480"), ("2", "1280x720"), ("3", "1920x1080")];

fn edit_hostname(ui: &Tui, s: &RefCell<Settings>) {
    let current = s.borrow().hostname.clone();
    let Some(name) = ui.input("Hostname", "Please enter a hostname", &current) else {
        return; // cancelled
    };
    if name.is_empty() || name.contains(' ') {
        ui.msgbox("Error", "A hostname can't be empty or contain spaces.");
        return;
    }
    s.borrow_mut().hostname = name;
}

fn edit_services(ui: &Tui, s: &RefCell<Settings>) {
    let on = s.borrow().services.clone();
    let rows: Vec<_> = SERVICES
        .iter()
        .enumerate()
        .map(|(i, (tag, desc))| (*tag, *desc, on.contains(&i)))
        .collect();
    if let Some(picked) = ui.checklist("Services", "Space toggles, Enter confirms.", &rows) {
        s.borrow_mut().services = picked;
    }
}

fn update(ui: &Tui) {
    for p in (0..=100).step_by(2) {
        ui.gauge("Update", "Downloading updates...", p);
        thread::sleep(Duration::from_millis(20));
    }
    ui.msgbox("Update", "Everything is up to date.");
}

fn main() {
    let settings = RefCell::new(Settings {
        hostname: "goodbox".into(),
        services: vec![0],
        resolution: 2,
        blanking: true,
    });
    let ui = Tui::new("boxconfig 1.0").expect("boxconfig needs a terminal");

    let display = Menu::new("Display")
        .item("D1 Resolution", "Set the screen resolution", |ui| {
            let current = settings.borrow().resolution;
            if let Some(r) = ui.radiolist("Resolution", "", &MODES, current) {
                settings.borrow_mut().resolution = r;
            }
        })
        .item("D2 Blanking", "Enable/disable screen blanking", |ui| {
            settings.borrow_mut().blanking =
                ui.yesno("Blanking", "Would you like to enable screen blanking?");
        });

    Menu::new("Box Configuration Tool")
        .buttons("Select", "Finish")
        .item("1 Hostname", "Set the visible name for this box", |ui| edit_hostname(ui, &settings))
        .item("2 Services", "Enable or disable services", |ui| edit_services(ui, &settings))
        .submenu("3 Display", "Configure display settings", display)
        .item("4 Update", "Update this box", |ui| update(ui))
        .item("5 Quit", "Leave without asking", |_| Flow::Back)
        .run(&ui);

    drop(ui); // restore the terminal before printing
    println!("{:#?}", settings.borrow());
}
```

## Next steps

* [Widgets](../guide/widgets.md): every dialog with a screenshot
* [Rust API reference](../reference/rust.md)
* `cargo doc --open` in `rust/` builds the rustdoc version of the API.
