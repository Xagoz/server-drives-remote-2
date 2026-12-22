# Keys and behaviour

## Keys

| Key | Action |
|---|---|
| ↑ ↓ | Move the highlight in a list, or scroll text |
| PgUp PgDn Home End | Move or scroll a page at a time, or to the start or end |
| Tab, Shift-Tab | Move focus between the list or field and the buttons |
| ← → | Switch between buttons (from a list, move to the buttons; in an input field, move the cursor) |
| Enter | Press the focused button. If the list or field has focus, this means **Ok** |
| Esc | Cancel: press the last button (Cancel, No, Back or Finish). In a message box, Esc is the same as Ok |
| Space | Toggle a check box, or mark a radio button. On a button, press it |
| a letter or digit | In a list, jump to the next row whose tag starts with it (not case-sensitive) |
| y / n | In a yes/no dialog, answer it |

The highlighted list row stays red while the focus is on the buttons, so the user can always see what will be chosen.

## Automatic sizing

You never give a dialog a size. Each time it draws, libgoodtui:

1. measures the text, the list rows, the buttons and the title
2. limits the text width to about 70 columns so it's easy to read (the text box can use the full screen width)
3. wraps the text at word boundaries
4. if the dialog is too tall, shrinks the list (down to 3 visible rows, which then scroll) before it cuts the text short
5. centers the dialog and draws a shadow

Message, yes/no and text boxes never cut text short. They scroll instead, with a scroll bar on the right.

When the terminal is resized, the current dialog redraws at the new size straight away. If the terminal is very small, libgoodtui shows "Terminal too small" until it's made bigger. Esc still works then.

## Lifecycle

* The first dialog starts curses. You can also call `init` / `gt_init` / `Tui::new` yourself, for example to set a back title.
* `end` / `gt_end` / dropping the `Tui` restores the terminal. It's safe to call it more than once. A later dialog starts the UI again.
* Python and C call `end` at exit automatically.
* **Errors:** Python restores the terminal before printing an uncaught exception's traceback. Rust restores it before printing a panic message.
* **Ctrl-C:** in Python, Ctrl-C raises `KeyboardInterrupt` (the dialog returns as if cancelled first). In C and Rust, ncurses restores the terminal and the program exits, as usual for SIGINT.

## Input and output

libgoodtui opens `/dev/tty` and draws there. It only falls back to stdin and stdout if there's no controlling terminal. As a result:

* `result=$(./mytool)` and `./mytool | tee log` still show the dialogs.
* Output that **you** print while a dialog is visible goes underneath it and messes up the screen. Print after `end()`.

## Text encoding

All strings are UTF-8, including in input fields. Wide characters, like CJK, take two columns and are measured correctly. If the program's locale is `C`/`POSIX`, `gt_init` sets `LC_CTYPE` from the environment (`LANG`, `LC_ALL`) so that UTF-8 works. Control characters in text are shown as spaces.

## Threads

Curses is process-global. Use libgoodtui from one thread only. In Rust, the compiler enforces this (`Tui` is not `Send`).
