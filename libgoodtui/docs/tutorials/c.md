# Tutorial: C

In this tutorial you'll write **boxconfig**, a small `raspi-config` style tool in C. It has a main menu, a submenu, text input, a check list and a progress bar.

!!! note "Before you start"
    Build the library with `make` in the repository root (see [Installation](../install.md)). The commands below assume the repository is at `~/libgoodtui`. Change the paths if yours is somewhere else.

## 1. Hello, dialog

`hello.c`:

```c
#include <goodtui.h>

int main(void)
{
    gt_msgbox("Hello", "Hello from libgoodtui!");
    return 0;
}
```

Build and run:

```sh
cc -I ~/libgoodtui/c hello.c ~/libgoodtui/build/libgoodtui.a -lncursesw -o hello
./hello
```

(After `sudo make install`, `cc hello.c -lgoodtui -lncursesw -o hello` is enough.)

A few things you didn't have to do:

* **Start curses:** the first dialog calls `gt_init()` for you.
* **Stop curses:** libgoodtui registers `gt_end()` with `atexit()`, and ncurses restores the terminal on Ctrl-C.
* **Give a size:** every dialog sizes itself to its content and the screen.

It's still good style to call `gt_init()` at the start (to set a back title) and `gt_end()` when you're done with the UI.

## 2. Return values

All dialogs follow a few simple rules:

| Function | Returns |
|---|---|
| `gt_yesno` | `1` for Yes, `0` for No or Esc |
| `gt_menu`, `gt_radiolist` | the chosen **index**, or `-1` if cancelled |
| `gt_checklist` | the number of checked rows, or `-1` if cancelled |
| `gt_input`, `gt_password` | `1` on Ok, `0` if cancelled |
| `gt_msgbox`, `gt_textbox`, `gt_gauge`, `gt_infobox` | nothing |

When a dialog is cancelled, **your data is left untouched**. A cancelled `gt_input()` doesn't change your buffer, and a cancelled `gt_checklist()` doesn't change your array. So you can pass your real variables in without worrying about it.

```c
if (gt_yesno("Reboot", "Would you like to reboot now?"))
    reboot_now();
```

## 3. Reading text

`gt_input()` edits a buffer that you own. Whatever is in the buffer when you call it is shown as the initial value:

```c
char name[64] = "goodbox";
if (gt_input("Hostname", "Please enter a hostname", name, sizeof name))
    printf("new hostname: %s\n", name);   /* after gt_end()! */
```

The user can't type more than `sizeof name - 1` bytes. The result is always NUL-terminated and UTF-8 encoded.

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

## 4. Lists

A list is an array of `gt_item`, which holds a **tag** (first column) and a **description**:

```c
static const gt_item items[] = {
    {"1 Hostname", "Set the visible name for this box"},
    {"2 Services", "Enable or disable services"},
};
int choice = gt_menu("Box Configuration Tool", NULL, items, 2, 0);
```

The last argument is the row that starts highlighted. The `text` argument (`NULL` here) is optional text shown above the list.

A check list takes an `int` array with one flag per row. The array holds the initial state and receives the result:

```c
static const gt_item svc[] = {
    {"ssh", "Secure shell server"}, {"vnc", "Remote desktop"},
    {"spi", "SPI interface"},       {"i2c", "I2C interface"},
};
int on[4] = {1, 0, 0, 1};
if (gt_checklist("Services", "Space toggles, Enter confirms.", svc, 4, on) >= 0) {
    /* on[] now holds the user's choices */
}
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

`gt_radiolist()` is like `gt_menu()`, but the choice is shown as `(*)`.

## 5. The main menu loop

A raspi-config style tool is a menu in a loop. Keep the last choice in `last` so the highlight stays where the user left it:

```c
int last = 0, choice;
for (;;) {
    gt_buttons("Select", "Finish");
    choice = gt_menu("Box Configuration Tool", NULL, items, 4, last);
    if (choice < 0)
        break;                 /* <Finish> or Esc */
    last = choice;
    switch (choice) {
    case 0: edit_hostname(); break;
    /* ... */
    }
}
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

!!! important "gt_buttons() applies to one dialog"
    `gt_buttons("Select", "Finish")` renames the buttons of the **next dialog only**. After that, the defaults come back. That's why it's called inside the loop, before every `gt_menu()`. Pass `NULL` for a button you don't want to rename.

A **submenu** is the same pattern in its own function, with `gt_buttons("Select", "Back")`. When the function returns, you're back in the main menu.

## 6. Progress

`gt_gauge()` and `gt_infobox()` **draw and return immediately**, so your work keeps running:

```c
for (int p = 0; p <= 100; p += 2) {
    gt_gauge("Update", "Downloading updates...", p);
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

The next dialog you call replaces the gauge.

## 7. Printing results

Don't write to stdout or stderr while dialogs are on screen, because it messes up the display. Call `gt_end()` first. After that, a later dialog would start the UI again if you need it.

## The complete program

```c
/* boxconfig: a tiny raspi-config style tool built with libgoodtui. */
#define _POSIX_C_SOURCE 200809L
#include <goodtui.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static char hostname[64] = "goodbox";
static int services[4] = {1, 0, 0, 0};
static int resolution = 2;

static const gt_item service_items[] = {
    {"ssh", "Secure shell server"}, {"vnc", "Remote desktop"},
    {"spi", "SPI interface"},       {"i2c", "I2C interface"},
};
static const gt_item modes[] = {{"1", "640x480"}, {"2", "1280x720"}, {"3", "1920x1080"}};

static void sleep_ms(long ms)
{
    struct timespec t = {ms / 1000, (ms % 1000) * 1000000L};
    nanosleep(&t, NULL);
}

static void edit_hostname(void)
{
    char buf[sizeof hostname];
    strcpy(buf, hostname);                       /* start with the current value */
    if (!gt_input("Hostname", "Please enter a hostname", buf, sizeof buf))
        return;                                  /* cancelled */
    if (buf[0] == '\0' || strchr(buf, ' ')) {
        gt_msgbox("Error", "A hostname can't be empty or contain spaces.");
        return;
    }
    strcpy(hostname, buf);
}

static void display_menu(void)
{
    static const gt_item items[] = {
        {"D1 Resolution", "Set the screen resolution"},
        {"D2 Blanking",   "Enable/disable screen blanking"},
    };
    int last = 0, choice;
    for (;;) {
        gt_buttons("Select", "Back");
        choice = gt_menu("Display", NULL, items, 2, last);
        if (choice < 0)
            return;                              /* <Back> or Esc */
        last = choice;
        if (choice == 0) {
            int r = gt_radiolist("Resolution", NULL, modes, 3, resolution);
            if (r >= 0)
                resolution = r;
        } else {
            gt_yesno("Blanking", "Would you like to enable screen blanking?");
        }
    }
}

static void update(void)
{
    for (int p = 0; p <= 100; p += 2) {
        gt_gauge("Update", "Downloading updates...", p);
        sleep_ms(20);
    }
    gt_msgbox("Update", "Everything is up to date.");
}

int main(void)
{
    static const gt_item items[] = {
        {"1 Hostname", "Set the visible name for this box"},
        {"2 Services", "Enable or disable services"},
        {"3 Display",  "Configure display settings"},
        {"4 Update",   "Update this box"},
    };
    int last = 0, choice;

    gt_init("boxconfig 1.0");
    for (;;) {
        gt_buttons("Select", "Finish");
        choice = gt_menu("Box Configuration Tool", NULL, items, 4, last);
        if (choice < 0)
            break;                               /* <Finish> or Esc */
        last = choice;
        switch (choice) {
        case 0: edit_hostname(); break;
        case 1: gt_checklist("Services", "Space toggles, Enter confirms.",
                             service_items, 4, services); break;
        case 2: display_menu(); break;
        case 3: update(); break;
        }
    }
    gt_end();                                    /* now it's safe to print */

    printf("hostname:   %s\nresolution: %s\nservices:  ", hostname, modes[resolution].desc);
    for (int i = 0; i < 4; i++)
        if (services[i])
            printf(" %s", service_items[i].tag);
    printf("\n");
    return 0;
}
```

Build it:

```sh
cc -Wall -I ~/libgoodtui/c boxconfig.c ~/libgoodtui/build/libgoodtui.a -lncursesw -o boxconfig
```

## Next steps

* [Widgets](../guide/widgets.md): every dialog with a screenshot
* [Keys and behaviour](../guide/behaviour.md): what the user can do, and how sizing works
* [C API reference](../reference/c.md)
