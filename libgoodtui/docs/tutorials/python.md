# Tutorial: Python

In this tutorial you'll build **boxconfig**, a small configuration tool in the style of `raspi-config`. It has a main menu, a submenu, text input, check lists, a progress bar, and it saves its settings to a file. The whole program is about 80 lines.

You'll learn to:

1. show a dialog
2. ask questions and handle Cancel
3. let the user choose from lists
4. write a menu loop by hand
5. let `App` write the loop for you
6. show progress while work is running
7. add finishing touches

!!! note "Before you start"
    Follow [Installation → Python](../install.md#python) so that `import goodtui` works. Then run the snippets below in a real terminal, not in an IDE's output pane.

## 1. Your first dialog

Create `hello.py`:

```python
import goodtui as ui

ui.msgbox("Hello from libgoodtui!")
```

Run it with `python3 hello.py`. A grey box with an `<Ok>` button appears on a blue background. Press Enter, and the program ends with your terminal back to normal.

You didn't start or stop curses, and you didn't give a size. The first dialog starts the UI, and it is shut down when the program exits. The box is sized to fit its text.

Add a title and a longer text:

```python
ui.msgbox("The hostname has been changed to 'goodbox'.", title="Hostname")
```

<!-- screen:msgbox -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌────────────────┤ Hostname ├─────────────────┐</span><span style="background:#0000aa">             </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ The hostname has been changed to &#x27;goodbox&#x27;. │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                    </span><span style="color:#ffffff;background:#aa0000">&lt;Ok&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                     </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                             </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">           </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└─────────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">            </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                               </span><span style="background:#0000aa">            </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

Text that is too long to fit wraps automatically. If it is taller than the screen, the box gets a scroll bar.

## 2. Asking questions

`yesno()` returns `True` or `False`:

```python
if ui.yesno("Would you like to reboot now?", title="Reboot"):
    print("rebooting...")
```

<!-- screen:yesno -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌──────────┤ Reboot ├───────────┐</span><span style="background:#0000aa">                    </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                               </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Would you like to reboot now? │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                               </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│     </span><span style="color:#ffffff;background:#aa0000">&lt;Yes&gt;</span><span style="color:#000000;background:#aaaaaa">           &lt;No&gt;      │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                               </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└───────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                   </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                 </span><span style="background:#0000aa">                   </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

`input()` returns the text that was typed, or **`None`** if the user pressed `<Cancel>` or Esc:

```python
name = ui.input("Please enter a hostname", title="Hostname", default="goodbox")
if name is None:
    print("cancelled")
else:
    print("new hostname:", name)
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

!!! tip "Always check for None"
    Every dialog that can be cancelled returns `None` when it is. That's how you implement "Back": if you get `None`, return from your function.

    `""` and `None` are different. `""` means the user pressed `<Ok>` with an empty field.

`password()` works the same way but shows `*` for each character.

!!! warning "Don't print while dialogs are on screen"
    Output from `print()` goes underneath the dialogs and messes up the screen. Collect your results and print them after the UI has ended (see step 5).

## 3. Choosing from lists

There are three list dialogs. All of them accept items in several forms. Use whichever is most convenient:

```python
{"ssh": "Secure shell server", "vnc": "Remote desktop"}   # dict: tag -> description
[("ssh", "Secure shell server"), ("vnc", "Remote desktop")] # pairs
["640x480", "1280x720", "1920x1080"]                        # tags only
```

The **tag** is the short name shown in the first column. It's also the value you get back.

**`menu()`** picks one row and returns its tag:

```python
choice = ui.menu({"net": "Network settings", "disp": "Display settings"},
                 title="Setup", text="What would you like to configure?")
```

**`radiolist()`** looks like a form: the selected option is marked `(*)`. Space marks a row, and Enter confirms the highlighted row.

```python
mode = ui.radiolist(["640x480", "1280x720", "1920x1080"],
                    title="Resolution", default="1920x1080")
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

**`checklist()`** lets the user toggle several options with Space. It returns the list of checked tags:

```python
enabled = ui.checklist(
    {"ssh": "Secure shell server", "vnc": "Remote desktop",
     "spi": "SPI interface", "i2c": "I2C interface"},
    title="Services", text="Space toggles, Enter confirms.",
    checked=["ssh", "i2c"])
```

<!-- screen:checklist -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌──────────┤ Services ├──────────┐</span><span style="background:#0000aa">                    </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Space toggles, Enter confirms. │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│  [*] ssh  Secure shell server  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│  </span><span style="color:#ffffff;background:#aa0000">[ ] vnc  Remote desktop     </span><span style="color:#000000;background:#aaaaaa">  │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│  [ ] spi  SPI interface        │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│  [*] i2c  I2C interface        │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│     &lt;Ok&gt;           &lt;Cancel&gt;    │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                 </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                   </span>
<span style="color:#aaaaaa;background:#0000aa">                  </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                  </span><span style="background:#0000aa">                   </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

!!! tip "Jump keys"
    In any list, typing a letter or digit jumps to the next row whose tag starts with it. That's why raspi-config style tags like `1 Hostname` and `2 Services` work well: the user presses `2` and then Enter.

## 4. A main menu, by hand

A raspi-config style tool is a menu in a loop: show the menu, run the chosen action, then show the menu again until the user picks `<Finish>`.

```python
import goodtui as ui

hostname = "goodbox"
while True:
    choice = ui.menu(
        [("1 Hostname", "Set the visible name for this box"),
         ("2 Reboot",   "Restart the box")],
        title="Box Configuration Tool", ok="Select", cancel="Finish")
    if choice is None:                 # <Finish> or Esc
        break
    if choice == "1 Hostname":
        hostname = ui.input("Please enter a hostname", default=hostname) or hostname
    elif choice == "2 Reboot":
        ui.yesno("Reboot now?")
```

`ok=` and `cancel=` rename the two buttons for that one dialog.

This works, but it gets repetitive once you have submenus. You also have to remember the last selected row yourself. The next step does that for you.

## 5. Let `App` run the loop

`App` is a main menu where each row runs a function. You attach functions with a decorator:

```python
import goodtui as ui

settings = {"hostname": "goodbox"}
app = ui.App("Box Configuration Tool", backtitle="boxconfig 1.0")

@app.action("1 Hostname", "Set the visible name for this box")
def hostname():
    name = ui.input("Please enter a hostname", title="Hostname",
                    default=settings["hostname"])
    if name:
        settings["hostname"] = name

app.run()
print("Settings:", settings)   # safe: the UI has ended
```

`app.run()` shows the menu until the user picks `<Finish>` (or presses Esc), then restores the terminal. The menu remembers the highlighted row, and the buttons are `<Select>` / `<Finish>` like in raspi-config.

**Submenus** are menus too. `submenu()` adds a row that opens one, and returns it so you can attach actions to it:

```python
display = app.submenu("3 Display", "Configure display settings")

@display.action("D1 Resolution", "Set the screen resolution")
def resolution():
    ...
```

Submenus get `<Select>` / `<Back>` buttons.

An action can **close its menu** by returning `ui.BACK`. That's useful for a "Save and quit" row:

```python
@app.action("5 Save", "Save settings and quit")
def save():
    write_settings()
    return ui.BACK
```

## 6. Long-running work

`gauge()` and `infobox()` draw and return **immediately**, so your code keeps running while the user sees them.

The easiest way to use them is `progress()`, which wraps any iterable:

```python
import time

for _ in ui.progress(range(50), "Downloading updates...", title="Update"):
    time.sleep(0.02)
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

For finer control, call `gauge(percent, text, title)` as often as you like:

```python
for i, url in enumerate(urls):
    ui.gauge(100 * i // len(urls), f"Fetching {url}", title="Download")
    fetch(url)
```

For work where you can't measure progress, show an info box. It stays on screen until the next dialog replaces it:

```python
ui.infobox("Applying settings...", title="Please wait")
apply_settings()
ui.msgbox("Done!")
```

## 7. Finishing touches

* **Back title:** `App(..., backtitle="boxconfig 1.0")` (or `ui.backtitle("...")`) puts text in the top-left corner.
* **Button labels:** most dialogs accept `ok=` and `cancel=`, and `yesno()` accepts `yes=` and `no=`.
* **Colors:** `ui.color("selected", ui.BLACK, ui.GREEN)`. See [Theming](../guide/theming.md).
* **Errors:** if your code raises an exception, libgoodtui restores the terminal *before* the traceback is printed, so you can read it. Ctrl-C raises `KeyboardInterrupt` as usual.

## The complete program

Here is all of boxconfig. It loads and saves its settings in `boxconfig.json`.

```python
#!/usr/bin/env python3
"""boxconfig: a tiny raspi-config style tool built with libgoodtui."""
import json
import time

import goodtui as ui

SETTINGS_FILE = "boxconfig.json"

try:
    with open(SETTINGS_FILE) as f:
        settings = json.load(f)
except FileNotFoundError:
    settings = {"hostname": "goodbox", "services": ["ssh"], "resolution": "1920x1080",
                "blanking": True}

app = ui.App("Box Configuration Tool", backtitle="boxconfig 1.0")


@app.action("1 Hostname", "Set the visible name for this box")
def hostname():
    name = ui.input("Please enter a hostname", title="Hostname",
                    default=settings["hostname"])
    if name is None:          # the user pressed <Cancel> or Esc
        return
    if not name or " " in name:
        ui.msgbox("A hostname can't be empty or contain spaces.", title="Error")
        return
    settings["hostname"] = name


@app.action("2 Services", "Enable or disable services")
def services():
    picked = ui.checklist(
        {"ssh": "Secure shell server", "vnc": "Remote desktop",
         "spi": "SPI interface", "i2c": "I2C interface"},
        title="Services", text="Space toggles, Enter confirms.",
        checked=settings["services"])
    if picked is not None:
        settings["services"] = picked


display = app.submenu("3 Display", "Configure display settings")


@display.action("D1 Resolution", "Set the screen resolution")
def resolution():
    mode = ui.radiolist(["640x480", "1280x720", "1920x1080"], title="Resolution",
                        default=settings["resolution"])
    if mode:
        settings["resolution"] = mode


@display.action("D2 Blanking", "Enable/disable screen blanking")
def blanking():
    settings["blanking"] = ui.yesno("Would you like to enable screen blanking?",
                                    title="Blanking")


@app.action("4 Update", "Update this box")
def update():
    for _ in ui.progress(range(50), "Downloading updates...", title="Update"):
        time.sleep(0.02)
    ui.msgbox("Everything is up to date.", title="Update")


@app.action("5 Save", "Save settings and quit")
def save():
    with open(SETTINGS_FILE, "w") as f:
        json.dump(settings, f, indent=2)
    return ui.BACK              # close the main menu: the app ends


app.run()
print("Settings:", settings)
```

## Next steps

* The [Widgets](../guide/widgets.md) page shows every dialog and its options.
* [Recipes](recipes.md) has patterns such as input validation, wizards and running commands with a progress bar.
* The [Python API reference](../reference/python.md) lists every function and argument.
