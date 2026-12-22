# C API reference

```c
#include <goodtui.h>
```

Link with `-lgoodtui -lncursesw` (or `build/libgoodtui.a -lncursesw`). All strings are UTF-8. libgoodtui copies any string it needs to keep, so temporary strings are fine. `title` and `text` may be `NULL`.

## Lifecycle

### gt_init

```c
int gt_init(const char *backtitle);
```

Starts the UI and sets the back title (`NULL` keeps the current one). If the UI is already running, it only sets the title. Returns `0` on success, or `-1` if no terminal is available.

You don't have to call it: the first dialog calls `gt_init(NULL)` for you.

### gt_end

```c
void gt_end(void);
```

Restores the terminal. It's safe to call it more than once. It's also registered with `atexit()`. A later dialog starts the UI again.

### gt_suspend, gt_resume

```c
void gt_suspend(void);
void gt_resume(void);
```

`gt_suspend` gives the terminal back, for example to run a program that asks for something itself. `gt_resume` returns to the UI and repaints it.

### gt_backtitle

```c
void gt_backtitle(const char *text);
```

Sets the text in the top-left corner of the screen. `NULL` removes it.

### gt_buttons

```c
void gt_buttons(const char *ok, const char *cancel);
```

Renames the buttons of the **next dialog only**. `NULL` keeps that button's default. For a yes/no dialog, `ok` and `cancel` rename Yes and No. For a message box or text box, only `ok` is used.

### gt_color

```c
void gt_color(int slot, int fg, int bg);
```

Recolors one part of the UI. `slot` is one of `GT_ROOT`, `GT_WINDOW`, `GT_BORDER`, `GT_SHADOW`, `GT_TITLE`, `GT_SELECTED`, `GT_BUTTON`, `GT_BUTTON_ACTIVE`, `GT_ENTRY`, `GT_GAUGE`. The colors are `GT_BLACK` … `GT_WHITE`, optionally combined with `| GT_BRIGHT`. See [Theming](../guide/theming.md).

## Types

### gt_item

```c
typedef struct {
    const char *tag;    /* first column; also used for jump keys */
    const char *desc;   /* second column; may be NULL */
} gt_item;
```

A row of a menu, radio list or check list.

## Dialogs that wait for the user

### gt_msgbox

```c
void gt_msgbox(const char *title, const char *text);
```

Shows `text` with an `<Ok>` button. Long text scrolls.

### gt_yesno

```c
int gt_yesno(const char *title, const char *text);
```

Returns `1` for Yes, or `0` for No and Esc.

### gt_live

```c
int gt_live(const char *title, const char *(*update)(void *arg), void *arg, int ms);
```

A message that refreshes itself. `update(arg)` is called every `ms` milliseconds and returns the text to show, which must stay valid until the next call. Return `NULL` to close the dialog. Returns `1` for Ok, `0` for Cancel and Esc, or `-1` if `update` closed it.

### gt_menu

```c
int gt_menu(const char *title, const char *text,
            const gt_item *items, int n, int selected);
```

Picks one of `n` rows. `selected` is the row that starts highlighted. Returns the chosen index, or `-1` if cancelled (or if `n <= 0`). The buttons default to `<Ok>` / `<Cancel>`.

### gt_radiolist

```c
int gt_radiolist(const char *title, const char *text,
                 const gt_item *items, int n, int selected);
```

Like `gt_menu`, but shows `(*)` / `( )` marks. `selected` starts marked; pass `-1` for none. Returns the marked index (or the highlighted one if nothing was marked), or `-1` if cancelled.

### gt_checklist

```c
int gt_checklist(const char *title, const char *text,
                 const gt_item *items, int n, int *checked);
```

`checked` points to `n` ints (non-zero means checked), which give the initial state and receive the result. It may be `NULL`, in which case everything starts unchecked. Returns the number of checked rows, or `-1` if cancelled. **`checked` is not changed when the dialog is cancelled.**

### gt_input, gt_password

```c
int gt_input   (const char *title, const char *text, char *buf, size_t size);
int gt_password(const char *title, const char *text, char *buf, size_t size);
```

Edits the NUL-terminated string in `buf`, which has room for `size` bytes. Its contents are the initial value. Returns `1` on Ok (`buf` holds the new value) or `0` if cancelled (**`buf` is not changed**). The user can't type past `size - 1` bytes. `gt_password` shows `*` for each character.

### gt_textbox

```c
void gt_textbox(const char *title, const char *text);
```

A scrollable viewer for long text, as wide as the screen allows.

## Dialogs that return immediately

### gt_gauge

```c
void gt_gauge(const char *title, const char *text, int percent);
```

Draws a progress bar (`percent` is clamped to 0–100) and returns without waiting for a key. Call it again to update.

### gt_infobox

```c
void gt_infobox(const char *title, const char *text);
```

Draws a message and returns without waiting for a key.

## Constants

```c
#define GT_VERSION "0.1.0"
```
