# Python API reference

```python
import goodtui as ui
```

Every argument after the first can be passed by keyword. Strings are `str`. Any dialog that can be cancelled returns `None` when it is.

## Items

`menu`, `radiolist` and `checklist` accept items in any of these forms:

| Form | Example |
|---|---|
| dict | `{"ssh": "Secure shell", "vnc": "Remote desktop"}` |
| pairs | `[("ssh", "Secure shell"), ("vnc", "Remote desktop")]` |
| triples (check list) | `[("ssh", "Secure shell", True), ...]`, where the third value is the initial checked state |
| tags only | `["ssh", "vnc"]` |

The values returned are **tags**. Passing an empty list raises `ValueError`.

## Dialogs

### msgbox

```python
msgbox(text, title="", ok=None)
```

Shows a message with an `<Ok>` button (renamed by `ok`). Long text scrolls.

### yesno

```python
yesno(text, title="", yes=None, no=None) -> bool
```

Returns `True` for Yes, or `False` for No and Esc. `yes` and `no` rename the buttons.

### live

```python
live(update, title=None, interval=1.0, ok=None, cancel=None) -> bool | None
```

Shows text that refreshes itself: `update()` is called every `interval` seconds and returns the text, or `None` to close the dialog. Returns `True` for Ok, `False` for Cancel and Esc, or `None` if `update` closed it.

### suspended

```python
with suspended():
    subprocess.run(["sudo", "-v"])
```

Gives the terminal back inside the block, then repaints the screen.

### menu

```python
menu(items, title="", text="", default=None, ok=None, cancel=None) -> str | None
```

Picks one row and returns its tag. `default` is a tag or an index, and sets the row that starts highlighted. `ok` and `cancel` rename the buttons (`<Ok>`/`<Cancel>` by default).

### radiolist

```python
radiolist(items, title="", text="", default=None, ok=None, cancel=None) -> str | None
```

Picks one option, shown with `(*)`. `default` (a tag or index) starts marked. Returns the chosen tag.

### checklist

```python
checklist(items, title="", text="", checked=(), ok=None, cancel=None) -> list[str] | None
```

Toggles options with Space. `checked` is a collection of tags that start checked. Returns the checked tags in item order.

### input

```python
input(text, title="", default="", maxlen=1024, ok=None, cancel=None) -> str | None
```

Reads a line of text, starting with `default`. `maxlen` is the maximum length in UTF-8 **bytes**.

### password

```python
password(text, title="", maxlen=1024, ok=None, cancel=None) -> str | None
```

Like `input`, but shows `*` for each character.

### textbox

```python
textbox(text, title="", ok=None)
```

A scrollable viewer for long text.

### gauge

```python
gauge(percent, text="", title="")
```

Draws a progress bar and returns immediately.

### infobox

```python
infobox(text, title="")
```

Draws a message and returns immediately.

### progress

```python
progress(iterable, text="", title="", total=None)  # generator
```

Yields the items of `iterable` and updates a gauge as you go. `total` is taken from `len(iterable)` if possible. Otherwise the iterable is first read into a list.

```python
for f in ui.progress(files, "Copying..."):
    copy(f)
```

## Lifecycle and appearance

### init

```python
init(backtitle=None)
```

Starts the UI (optional). Raises `RuntimeError` if there is no terminal.

### end

```python
end()
```

Restores the terminal. It's safe to call it more than once. It's also called at exit and before an uncaught exception's traceback is printed.

### backtitle

```python
backtitle(text)
```

Sets (or, with `None`, clears) the text in the top-left corner.

### color

```python
color(part, fg, bg)
```

`part` is one of `"root"`, `"window"`, `"border"`, `"shadow"`, `"title"`, `"selected"`, `"button"`, `"button_active"`, `"entry"`, `"gauge"`. The colors are `BLACK`, `RED`, `GREEN`, `YELLOW`, `BLUE`, `MAGENTA`, `CYAN` and `WHITE`, plus `BRIGHT` for the bright variant (`WHITE + BRIGHT`). See [Theming](../guide/theming.md).

## Menu builders

### Menu

```python
Menu(title="", text="", ok="Select", cancel="Back")
```

A menu whose rows call functions.

`menu.action(tag, desc="")`
:   Decorator that adds a row calling the decorated function (with no arguments).

`menu.add(tag, desc, fn)`
:   Adds a row calling `fn()`. Returns the menu, so calls can be chained.

`menu.submenu(tag, desc="", title=None, text="")`
:   Adds a row that opens a new `Menu` and returns it. Its title defaults to `tag`.

`menu.run()`
:   Shows the menu until the user presses the cancel button or Esc, or until an action returns `BACK`. The highlighted row is remembered between rounds.

### App

```python
App(title="", text="", backtitle=None, ok="Select", cancel="Finish")
```

A `Menu` for the top level. `run()` calls `init(backtitle)` first and `end()` afterwards (even if an exception is raised), so you can print freely once it returns.

### BACK

Return `ui.BACK` from an action to close the menu it was called from. Returned from a top-level `App` action, it ends the app.

## Environment

`GOODTUI_LIB`
:   The path of the shared library to load, which overrides the normal search.

## Version

`goodtui.__version__`: `"0.1.0"`
