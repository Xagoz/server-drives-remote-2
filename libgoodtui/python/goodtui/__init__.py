"""libgoodtui: raspi-config style terminal dialogs, designed for humans.

    import goodtui as ui

    if ui.yesno("Enable SSH?"):
        ...
    name = ui.input("Hostname:", default="goodbox")
    choice = ui.menu({"net": "Network", "disp": "Display"}, title="Setup")

Or build a whole menu-driven tool with ``App`` (see ``App``'s docstring).
Curses starts on the first dialog and stops at exit, on an uncaught
exception, or when you call ``end()``.
"""
import atexit
import contextlib
import ctypes
import ctypes.util
import os
import sys

__version__ = "0.1.0"
__all__ = [
    "init", "end", "backtitle", "color", "msgbox", "yesno", "menu", "radiolist",
    "checklist", "live", "suspended", "input", "password", "textbox", "gauge", "infobox", "progress",
    "Menu", "App", "BACK",
    "BLACK", "RED", "GREEN", "YELLOW", "BLUE", "MAGENTA", "CYAN", "WHITE", "BRIGHT",
]

BLACK, RED, GREEN, YELLOW, BLUE, MAGENTA, CYAN, WHITE, BRIGHT = range(9)
_SLOTS = ["root", "window", "border", "shadow", "title", "selected",
          "button", "button_active", "entry", "gauge"]


def _load():
    ext = "dylib" if sys.platform == "darwin" else "so"
    here = os.path.dirname(os.path.abspath(__file__))
    candidates = [
        os.environ.get("GOODTUI_LIB"),
        os.path.join(here, "libgoodtui." + ext),
        os.path.join(here, "..", "..", "build", "libgoodtui." + ext),
        ctypes.util.find_library("goodtui"),
    ]
    for path in filter(None, candidates):
        try:
            return ctypes.CDLL(path)
        except OSError:
            pass
    raise ImportError("libgoodtui not found: run `make python` (or `make install`), "
                      "or point GOODTUI_LIB at libgoodtui." + ext)


_lib = _load()


class _Item(ctypes.Structure):
    _fields_ = [("tag", ctypes.c_char_p), ("desc", ctypes.c_char_p)]


_s, _i, _ip = ctypes.c_char_p, ctypes.c_int, ctypes.POINTER(ctypes.c_int)
for _name, _res, _args in [
    ("init", _i, [_s]), ("end", None, []), ("backtitle", None, [_s]),
    ("color", None, [_i, _i, _i]), ("buttons", None, [_s, _s]),
    ("msgbox", None, [_s, _s]), ("yesno", _i, [_s, _s]),
    ("live", _i, [_s, ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p), ctypes.c_void_p, _i]),
    ("suspend", None, []), ("resume", None, []),
    ("menu", _i, [_s, _s, ctypes.POINTER(_Item), _i, _i]),
    ("radiolist", _i, [_s, _s, ctypes.POINTER(_Item), _i, _i]),
    ("checklist", _i, [_s, _s, ctypes.POINTER(_Item), _i, _ip]),
    ("input", _i, [_s, _s, ctypes.c_char_p, ctypes.c_size_t]),
    ("password", _i, [_s, _s, ctypes.c_char_p, ctypes.c_size_t]),
    ("textbox", None, [_s, _s]), ("gauge", None, [_s, _s, _i]), ("infobox", None, [_s, _s]),
]:
    _f = getattr(_lib, "gt_" + _name)
    _f.restype, _f.argtypes = _res, _args


def _b(s):
    return None if s is None else str(s).encode("utf-8", "replace")


def _items(items):
    """Accept {tag: desc}, [(tag, desc)], [(tag, desc, checked)] or [tag]."""
    if isinstance(items, dict):
        items = items.items()
    out = []
    for it in items:
        if isinstance(it, (str, bytes)):
            it = (it,)
        it = tuple(it)
        out.append((str(it[0]), str(it[1]) if len(it) > 1 else "", bool(it[2]) if len(it) > 2 else False))
    if not out:
        raise ValueError("a list dialog needs at least one item")
    arr = (_Item * len(out))(*[_Item(_b(t), _b(d)) for t, d, _ in out])
    return out, arr


def _index(items, default):
    if default is None:
        return 0
    if isinstance(default, int) and not isinstance(default, bool):
        return default
    for i, it in enumerate(items):
        if it[0] == default:
            return i
    return 0


def _labels(ok, cancel):
    if ok is not None or cancel is not None:
        _lib.gt_buttons(_b(ok), _b(cancel))


# ---- lifecycle -------------------------------------------------------------

def init(backtitle=None):
    """Start curses (optional: the first dialog does it for you)."""
    if _lib.gt_init(_b(backtitle)) != 0:
        raise RuntimeError("libgoodtui: no usable terminal")


def end():
    """Restore the terminal. Safe to call more than once."""
    _lib.gt_end()


@contextlib.contextmanager
def suspended():
    """Give the terminal back inside a ``with`` block, then repaint."""
    _lib.gt_suspend()
    try:
        yield
    finally:
        _lib.gt_resume()


def backtitle(text):
    """Set the text in the top-left corner of the screen (None clears it)."""
    _lib.gt_backtitle(_b(text))


def color(part, fg, bg):
    """Re-theme a part of the UI, e.g. ``color("root", WHITE, GREEN)``.

    Parts: root, window, border, shadow, title, selected, button,
    button_active, entry, gauge. Add BRIGHT to a color for its bright variant.
    """
    _lib.gt_color(_SLOTS.index(part), fg, bg)


_prev_hook = sys.excepthook


def _excepthook(*exc):
    end()  # restore the terminal so the traceback is readable
    _prev_hook(*exc)


sys.excepthook = _excepthook
atexit.register(end)


# ---- dialogs ---------------------------------------------------------------

def live(update, title=None, interval=1.0, ok=None, cancel=None):
    """Show text that refreshes itself every ``interval`` seconds.

    ``update()`` returns the text, or None to close the dialog. Returns True
    for <Ok>, False for <Cancel>/Esc and None if ``update`` closed it.
    """
    keep, error = [None], []

    def call(_):
        try:
            text = update()
        except BaseException as e:  # re-raised below, not through C
            error.append(e)
            return None
        if text is None:
            return None
        keep[0] = ctypes.create_string_buffer(_b(text))
        return ctypes.addressof(keep[0])

    _labels(ok, cancel)
    r = _lib.gt_live(_b(title), _lib.gt_live.argtypes[1](call), None, max(1, int(interval * 1000)))
    if error:
        raise error[0]
    return None if r < 0 else r == 1


def msgbox(text, title="", ok=None):
    """Show a message with an <Ok> button."""
    _labels(ok, None)
    _lib.gt_msgbox(_b(title), _b(text))


def yesno(text, title="", yes=None, no=None):
    """Ask a yes/no question. Returns True or False (Esc = False)."""
    _labels(yes, no)
    return bool(_lib.gt_yesno(_b(title), _b(text)))


def menu(items, title="", text="", default=None, ok=None, cancel=None):
    """Pick one item. Returns its tag, or None if cancelled.

    items: {tag: desc}, [(tag, desc)] or [tag]. default: a tag or index.
    """
    its, arr = _items(items)
    _labels(ok, cancel)
    r = _lib.gt_menu(_b(title), _b(text), arr, len(its), _index(its, default))
    return None if r < 0 else its[r][0]


def radiolist(items, title="", text="", default=None, ok=None, cancel=None):
    """Pick one item from (*) radio buttons. Returns its tag, or None."""
    its, arr = _items(items)
    _labels(ok, cancel)
    sel = _index(its, default) if default is not None else -1
    r = _lib.gt_radiolist(_b(title), _b(text), arr, len(its), sel)
    return None if r < 0 else its[r][0]


def checklist(items, title="", text="", checked=(), ok=None, cancel=None):
    """Toggle items with Space. Returns the list of checked tags, or None.

    Start items checked with ``checked=["tag", ...]`` or (tag, desc, True).
    """
    its, arr = _items(items)
    flags = (ctypes.c_int * len(its))(*[int(c or t in checked) for t, _, c in its])
    _labels(ok, cancel)
    if _lib.gt_checklist(_b(title), _b(text), arr, len(its), flags) < 0:
        return None
    return [t for (t, _, _), f in zip(its, flags) if f]


def _entry(fn, text, title, default, maxlen, ok, cancel):
    init = _b(default or "")[:maxlen].decode("utf-8", "ignore").encode("utf-8")
    buf = ctypes.create_string_buffer(init, maxlen + 1)
    _labels(ok, cancel)
    if not fn(_b(title), _b(text), buf, maxlen + 1):
        return None
    return buf.value.decode("utf-8", "replace")


def input(text, title="", default="", maxlen=1024, ok=None, cancel=None):
    """Ask for a line of text. Returns the string, or None if cancelled."""
    return _entry(_lib.gt_input, text, title, default, maxlen, ok, cancel)


def password(text, title="", maxlen=1024, ok=None, cancel=None):
    """Like input() but shows * for each character."""
    return _entry(_lib.gt_password, text, title, "", maxlen, ok, cancel)


def textbox(text, title="", ok=None):
    """Show long text (a file, a log, ...) in a scrollable viewer."""
    _labels(ok, None)
    _lib.gt_textbox(_b(title), _b(text))


def gauge(percent, text="", title=""):
    """Draw a progress bar and return immediately. Call again to update."""
    _lib.gt_gauge(_b(title), _b(text), int(percent))


def infobox(text, title=""):
    """Draw a message and return immediately (e.g. "Please wait...")."""
    _lib.gt_infobox(_b(title), _b(text))


def progress(iterable, text="", title="", total=None):
    """Wrap an iterable and show a gauge while you loop over it.

        for f in ui.progress(files, "Copying..."):
            copy(f)
    """
    if total is None:
        try:
            total = len(iterable)
        except TypeError:
            iterable = list(iterable)
            total = len(iterable)
    for i, x in enumerate(iterable):
        gauge(100 * i // max(total, 1), text, title)
        yield x
    gauge(100, text, title)


# ---- menu-driven apps ------------------------------------------------------

BACK = object()  # return this from an action to close its menu


class Menu:
    """A menu whose rows run functions. Loops until the user goes back.

        settings = Menu("Settings")

        @settings.action("1 Network", "Configure the network")
        def network():
            ...
    """

    def __init__(self, title="", text="", ok="Select", cancel="Back"):
        self.title, self.text, self.ok, self.cancel = title, text, ok, cancel
        self.entries = []

    def action(self, tag, desc=""):
        """Decorator: add a row that calls the decorated function."""
        def deco(fn):
            self.entries.append((tag, desc, fn))
            return fn
        return deco

    def add(self, tag, desc, fn):
        """Add a row that calls fn(). Returns self, so calls can be chained."""
        self.entries.append((tag, desc, fn))
        return self

    def submenu(self, tag, desc="", title=None, text=""):
        """Add a row that opens a nested Menu, and return that Menu."""
        sub = Menu(title or tag, text, ok=self.ok)
        self.entries.append((tag, desc, sub.run))
        return sub

    def run(self):
        last = 0
        while True:
            items = [(t, d) for t, d, _ in self.entries]
            its, arr = _items(items)
            _labels(self.ok, self.cancel)
            i = _lib.gt_menu(_b(self.title), _b(self.text), arr, len(its), last)
            if i < 0:
                return
            last = i
            if self.entries[i][2]() is BACK:
                return


class App(Menu):
    """The main menu of a raspi-config style tool.

        app = App("My Configuration Tool", backtitle="mybox v1.0")

        @app.action("1 Hostname", "Set the name of this computer")
        def hostname():
            name = input("New hostname:")
            ...

        display = app.submenu("2 Display", "Display settings")

        @display.action("D1 Blanking", "Enable/disable screen blanking")
        def blanking():
            ...

        app.run()
    """

    def __init__(self, title="", text="", backtitle=None, ok="Select", cancel="Finish"):
        super().__init__(title, text, ok, cancel)
        self.backtitle = backtitle

    def run(self):
        init(self.backtitle)
        try:
            super().run()
        finally:
            end()
