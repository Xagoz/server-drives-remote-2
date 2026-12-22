# libgoodtui

**Terminal dialogs that look like `raspi-config`, for C, Python and Rust.**

libgoodtui is for small tools that need a good text UI in a few lines of code: setup wizards, configuration menus, installers, and admin scripts for a Raspberry Pi or a server.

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

```python
import goodtui as ui

if ui.yesno("Would you like to reboot now?", title="Reboot"):
    reboot()
```

## Why libgoodtui?

Never give a size
:   Every dialog measures its content, wraps text, centers itself, scrolls when needed and redraws when the terminal is resized.

Small
:   The core is one C file of about 600 lines. The only dependency is ncursesw. The shared library is about 30 KB. The Python and Rust bindings need no other packages.

The same API in three languages
:   Learn it once. The C, Python and Rust versions have the same dialogs, the same keys and the same look.

Hard to leave the terminal broken
:   Curses starts with the first dialog. The terminal is restored when your program exits, on an uncaught Python exception, on a Rust panic and on Ctrl-C.

Works in shell pipelines
:   Dialogs draw on `/dev/tty`, so `choice=$(./mytool)` still works.

## What's included

| Dialog | What it does |
|---|---|
| [Message box](guide/widgets.md#message-box) | Shows text with an `<Ok>` button |
| [Yes/No](guide/widgets.md#yesno) | Asks a question |
| [Menu](guide/widgets.md#menu) | Picks one row (the raspi-config main screen) |
| [Radio list](guide/widgets.md#radio-list) | Picks one option, shown as `(*)` |
| [Check list](guide/widgets.md#check-list) | Toggles several options `[*]` |
| [Input / password](guide/widgets.md#input-and-password) | Reads a line of text |
| [Text box](guide/widgets.md#text-box) | Scrollable viewer for long text |
| [Gauge / info box](guide/widgets.md#gauge-and-info-box) | Progress and "please wait" screens that don't wait for input |

Python and Rust also include a **menu builder**. You describe a tree of menus and actions, and libgoodtui runs the loop for you.

## Where to start

* New here? [Install it](install.md), then follow the tutorial for your language: [Python](tutorials/python.md), [C](tutorials/c.md) or [Rust](tutorials/rust.md). Each one takes about 15 minutes.
* Looking for a pattern? See the [recipes](tutorials/recipes.md).
* Looking for a function? See the API reference for [C](reference/c.md), [Python](reference/python.md) or [Rust](reference/rust.md).
