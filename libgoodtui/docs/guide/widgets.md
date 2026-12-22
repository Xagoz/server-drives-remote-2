# Widgets

Every dialog, with a screenshot and the same call in each language. All screenshots are real captures of libgoodtui running in a 72×17 terminal.

Arguments common to all dialogs:

* **title**: shown in the top border. Optional (`""` / `NULL`).
* **text**: the message, or the text shown above a list or input field. It wraps automatically, and `\n` starts a new line.

## Message box

Shows a message until the user presses Enter or Esc. Long text gets a scroll bar.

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

```python
ui.msgbox("The hostname has been changed to 'goodbox'.", title="Hostname")
```
```c
gt_msgbox("Hostname", "The hostname has been changed to 'goodbox'.");
```
```rust
ui.msgbox("Hostname", "The hostname has been changed to 'goodbox'.");
```

## Yes/No

Asks a question. The user can also press **y** or **n**. Esc counts as "no".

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

```python
if ui.yesno("Would you like to reboot now?", title="Reboot"): ...
```
```c
if (gt_yesno("Reboot", "Would you like to reboot now?")) { ... }
```
```rust
if ui.yesno("Reboot", "Would you like to reboot now?") { ... }
```

## Menu

The raspi-config main screen: pick one row. Each row has a **tag** (first column) and a **description**. Enter picks the highlighted row.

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
choice = ui.menu({"1 System Options": "Configure system settings",
                  "2 Display Options": "Configure display settings"},
                 title="Device Configuration Tool", ok="Select", cancel="Finish")
# -> "2 Display Options", or None
```
```c
gt_item items[] = {{"1 System Options", "Configure system settings"},
                   {"2 Display Options", "Configure display settings"}};
gt_buttons("Select", "Finish");
int i = gt_menu("Device Configuration Tool", NULL, items, 2, 0);   /* -> 1, or -1 */
```
```rust
let rows = [("1 System Options", "Configure system settings"),
            ("2 Display Options", "Configure display settings")];
let i = ui.buttons("Select", "Finish").menu("Device Configuration Tool", "", &rows, 0);
// -> Some(1), or None
```

Python returns the **tag**. C and Rust return the **index**.

## Radio list

Picks exactly one option, marked `(*)`. Space marks the highlighted row. Enter confirms the highlighted row, and `<Ok>` confirms the marked row.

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

```python
mode = ui.radiolist(["640x480", "1280x720", "1920x1080"], title="Resolution",
                    text="Choose a resolution:", default="1920x1080")
```
```c
gt_item res[] = {{"1", "640x480"}, {"2", "1280x720"}, {"3", "1920x1080"}};
int r = gt_radiolist("Resolution", "Choose a resolution:", res, 3, 2);
```
```rust
let r = ui.radiolist("Resolution", "Choose a resolution:",
                     &[("1", "640x480"), ("2", "1280x720"), ("3", "1920x1080")], 2);
```

## Check list

Toggles any number of options with Space. Enter confirms.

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

```python
on = ui.checklist({"ssh": "Secure shell server", "vnc": "Remote desktop",
                   "spi": "SPI interface", "i2c": "I2C interface"},
                  title="Services", checked=["ssh", "i2c"])
# -> ["ssh", "vnc", "i2c"], or None
```
```c
int on[4] = {1, 0, 0, 1};
int n = gt_checklist("Services", NULL, svc, 4, on);   /* on[] updated; n = count or -1 */
```
```rust
let rows = [("ssh", "Secure shell server", true), ("vnc", "Remote desktop", false)];
let on = ui.checklist("Services", "", &rows);   // -> Some(vec![0, 1]), or None
```

## Input and password

Reads a line of text. The field scrolls horizontally if the text is longer than the box. `password` shows `*` for each character.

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

<!-- screen:password -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌────────────────┤ Wi-Fi ├─────────────────┐</span><span style="background:#0000aa">               </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Please enter the passphrase</span><span style="color:#aaaaaa;background:#aaaaaa">              </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ </span><span style="color:#ffffff;background:#0000aa">*******</span><span style="color:#aaaaaa;background:#0000aa">                                 </span><span style="color:#000000;background:#aaaaaa"> │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│        &lt;Ok&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                </span><span style="color:#000000;background:#aaaaaa">&lt;Cancel&gt;      │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">            </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└──────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">              </span>
<span style="color:#aaaaaa;background:#0000aa">             </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                            </span><span style="background:#0000aa">              </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

```python
name = ui.input("Please enter a hostname", title="Hostname", default="goodbox")
secret = ui.password("Please enter the passphrase", title="Wi-Fi")
```
```c
char name[64] = "goodbox";
if (gt_input("Hostname", "Please enter a hostname", name, sizeof name)) { ... }
```
```rust
let name: Option<String> = ui.input("Hostname", "Please enter a hostname", "goodbox");
let secret = ui.password("Wi-Fi", "Please enter the passphrase");
```

Editing keys: ←/→, Home/End (also Ctrl-A/Ctrl-E), Backspace, Delete, and Ctrl-U to clear the field.

## Text box

A scrollable viewer for long text: files, logs, licenses and command output. It's as wide as the screen allows.

<!-- screen:textbox -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="color:#000000;background:#aaaaaa">┌────────────────────────────┤ License ├─────────────────────────────┐</span><span style="background:#0000aa">  </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ files, to deal in the Software without restriction.</span><span style="color:#aaaaaa;background:#aaaaaa">              </span><span style="color:#000000;background:#aaaaaa">▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                                  </span><span style="color:#000000;background:#aaaaaa">▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ THE SOFTWARE IS PROVIDED &quot;AS IS&quot;, WITHOUT WARRANTY OF ANY KIND,  ▮ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES  ▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND         ▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ NONINFRINGEMENT.</span><span style="color:#aaaaaa;background:#aaaaaa">                                                 </span><span style="color:#000000;background:#aaaaaa">▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                                  </span><span style="color:#000000;background:#aaaaaa">▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│ Line 7</span><span style="color:#aaaaaa;background:#aaaaaa">                                                           </span><span style="color:#000000;background:#aaaaaa">▒ │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#ffffff;background:#aa0000">&lt;Ok&gt;</span><span style="color:#aaaaaa;background:#aaaaaa">                                </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                                                                    </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#000000;background:#aaaaaa">└────────────────────────────────────────────────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa"> </span>
<span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                                                                      </span><span style="background:#0000aa"> </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

```python
ui.textbox(open("LICENSE").read(), title="License")
```
```c
gt_textbox("License", license_text);
```
```rust
ui.textbox("License", &std::fs::read_to_string("LICENSE")?);
```

## Gauge and info box

These two **draw and return immediately**, without waiting for a key. Call `gauge` repeatedly to update the bar. The next dialog replaces whichever is on screen.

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

<!-- screen:infobox -->

<pre class="gt-screen"><span style="color:#aaaaaa;background:#0000aa"> mybox v1.0</span><span style="background:#0000aa">                                                             </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">┌─────┤ Please wait ├──────┐</span><span style="background:#0000aa">                       </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│ Applying settings...     │</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#aaaaaa;background:#aaaaaa">                          </span><span style="color:#000000;background:#aaaaaa">│</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                    </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#000000;background:#aaaaaa">└──────────────────────────┘</span><span style="color:#000000;background:#000000"> </span><span style="background:#0000aa">                      </span>
<span style="color:#aaaaaa;background:#0000aa">                     </span><span style="color:#aaaaaa;background:#0000aa"> </span><span style="color:#aaaaaa;background:#000000">                            </span><span style="background:#0000aa">                      </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span>
<span style="background:#0000aa">                                                                        </span></pre>

<!-- /screen -->

```python
for f in ui.progress(files, "Copying files...", title="Backup"):
    copy(f)

ui.gauge(62, "Downloading the latest version...", title="Update")
ui.infobox("Applying settings...", title="Please wait")
```
```c
gt_gauge("Update", "Downloading the latest version...", 62);
gt_infobox("Please wait", "Applying settings...");
```
```rust
ui.gauge("Update", "Downloading the latest version...", 62);
ui.infobox("Please wait", "Applying settings...");
```

## Menu builders (Python and Rust)

Python's `App`/`Menu` and Rust's `Menu` turn a tree of rows and functions into a complete menu-driven program. See the [Python tutorial](../tutorials/python.md#5-let-app-run-the-loop) and the [Rust tutorial](../tutorials/rust.md#5-the-menu-builder).
