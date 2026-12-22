# Theming

The default colors match `raspi-config` and other whiptail/newt tools: a blue background, grey windows, and red for the highlight and the focused button. You can recolor any of the ten parts of the UI.

Here's the default:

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

And here's the same menu after five `color` calls:

<!-- screen:theme -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#000000"> mybox v1.0</span><span style="background:#000000">                                                             </span>
<span style="background:#000000">                                                                        </span>
<span style="background:#000000">                                                                        </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">┌────────────────┤</span><span style="color:#0000aa;background:#aaaaaa"> Device Configuration Tool </span><span style="color:#000000;background:#aaaaaa">├────────────────┐</span><span style="background:#000000">     </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│  1 System Options   Configure system settings</span><span style="color:#aaaaaa;background:#aaaaaa">               </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│  </span><span style="color:#000000;background:#00aa00">2 Display Options  Configure display settings            </span><span style="color:#000000;background:#aaaaaa">  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│  3 Services         Enable or disable services</span><span style="color:#aaaaaa;background:#aaaaaa">              </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│  4 Update           Update this tool to the latest version  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│  5 About            Information about this tool             │</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│          &lt;Select&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                        </span><span style="color:#000000;background:#aaaaaa">&lt;Finish&gt;           │</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="color:#aaaaaa;background:#000000">    </span><span style="color:#000000;background:#aaaaaa">└─────────────────────────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#000000">    </span>
<span style="background:#000000">                                                                        </span>
<span style="background:#000000">                                                                        </span>
<span style="background:#000000">                                                                        </span></pre>

<!-- /screen -->

```python
ui.color("root",          ui.WHITE, ui.BLACK)
ui.color("shadow",        ui.BLACK, ui.BLACK)
ui.color("selected",      ui.BLACK, ui.GREEN)
ui.color("button_active", ui.BLACK, ui.GREEN)
ui.color("title",         ui.BLUE,  ui.WHITE)
```
```c
gt_color(GT_ROOT,          GT_WHITE, GT_BLACK);
gt_color(GT_SHADOW,        GT_BLACK, GT_BLACK);
gt_color(GT_SELECTED,      GT_BLACK, GT_GREEN);
gt_color(GT_BUTTON_ACTIVE, GT_BLACK, GT_GREEN);
gt_color(GT_TITLE,         GT_BLUE,  GT_WHITE);
```
```rust
use goodtui::{Color, Part};
ui.color(Part::Root,         Color::White, Color::Black);
ui.color(Part::Shadow,       Color::Black, Color::Black);
ui.color(Part::Selected,     Color::Black, Color::Green);
ui.color(Part::ButtonActive, Color::Black, Color::Green);
ui.color(Part::Title,        Color::Blue,  Color::White);
```

You can call `color` at any time, even before the first dialog. The change applies from the next draw onwards.

## Parts

| Part | Python | C | Rust | Default (fg on bg) |
|---|---|---|---|---|
| Background and back title | `"root"` | `GT_ROOT` | `Part::Root` | white on blue |
| Dialog body and text | `"window"` | `GT_WINDOW` | `Part::Window` | black on white |
| Frame | `"border"` | `GT_BORDER` | `Part::Border` | black on white |
| Drop shadow | `"shadow"` | `GT_SHADOW` | `Part::Shadow` | black on black |
| Title in the frame | `"title"` | `GT_TITLE` | `Part::Title` | black on white |
| Highlighted row | `"selected"` | `GT_SELECTED` | `Part::Selected` | bright white on red |
| Button | `"button"` | `GT_BUTTON` | `Part::Button` | black on white |
| Focused button | `"button_active"` | `GT_BUTTON_ACTIVE` | `Part::ButtonActive` | bright white on red |
| Input field | `"entry"` | `GT_ENTRY` | `Part::Entry` | bright white on blue |
| Filled part of a gauge | `"gauge"` | `GT_GAUGE` | `Part::Gauge` | bright white on blue |

## Colors

There are eight basic colors: black, red, green, yellow, blue, magenta, cyan and white. Each has a bright variant:

* **Python:** `ui.RED`, `ui.WHITE + ui.BRIGHT`, ...
* **C:** `GT_RED`, `GT_WHITE | GT_BRIGHT`, ...
* **Rust:** `Color::Red`, `Color::BrightWhite`, ...

In most terminals, "white" is light grey, and "bright white" is real white.

On terminals with only 8 colors, a bright foreground is shown as bold, and a bright background falls back to the normal color. On terminals without color, libgoodtui uses reverse video and underline instead, so it's still usable.
