# FAQ and troubleshooting

## The boxes are drawn with `q`, `x` and `lqqk` characters

Your terminal or locale doesn't support the line-drawing characters. Make sure you're using a UTF-8 locale (`echo $LANG` should end in `UTF-8`). If it still happens, try `export NCURSES_NO_UTF8_ACS=1`.

## Everything is black and white

The terminal reports no color support. Check `echo $TERM`: it should be something like `xterm-256color`, not `dumb` or `vt100`. libgoodtui still works without color; it uses reverse video for the highlight.

## `ImportError: libgoodtui not found`

The Python package can't find the shared library. Run `make python` in the repository, or `sudo make install`, or set `GOODTUI_LIB=/path/to/libgoodtui.so`. See [Installation](install.md#python).

## `fatal error: curses.h: No such file or directory`

Install the ncurses development package, for example `sudo apt install libncurses-dev`. See [Installation](install.md).

## My `print()` output is garbled or disappears

Anything printed while the UI is running ends up under the dialogs. When the UI ends, the terminal switches back to its normal screen, so the output disappears. Print after `end()` (Python), `gt_end()` (C) or `drop(ui)` (Rust), or after `App.run()` returns.

## Can I use it over SSH?

Yes. It only needs a terminal.

## Can I use it in a script whose stdout is redirected?

Yes. Dialogs are drawn on `/dev/tty`, so `x=$(mytool)` works. See the [shell script recipe](tutorials/recipes.md#use-a-dialog-from-a-shell-script).

## Does it support the mouse?

No. libgoodtui is keyboard-only, like raspi-config. Leaving the mouse out keeps the library small.

## Can I put two widgets in one dialog, or build my own layout?

No. libgoodtui is a small set of complete dialogs, like whiptail. If you need forms with many fields, consider a full toolkit such as `dialog`, Textual (Python) or ratatui (Rust).

## Does it work on Windows?

Not natively. It needs ncurses. It works under WSL.

## How small is it?

The C core is one file of about 600 lines. A stripped `libgoodtui.so` is about 30 KB, and the only run-time dependency is ncursesw, which is already installed on almost every Linux system.
