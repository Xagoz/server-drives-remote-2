//! raspi-config style terminal dialogs, designed for humans.
//!
//! ```no_run
//! let ui = goodtui::Tui::new("my tool v1.0").unwrap();
//! if ui.yesno("Setup", "Enable SSH?") {
//!     let name = ui.input("Hostname", "New hostname:", "goodbox");
//! }
//! match ui.menu("Setup", "", &[("1", "Network"), ("2", "Display")], 0) {
//!     Some(0) => { /* network */ }
//!     Some(_) => { /* display */ }
//!     None => {} // cancelled
//! }
//! ```
//!
//! For whole menu-driven tools see [`Menu`]. The terminal is restored when
//! the [`Tui`] is dropped, including during a panic unwind.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

mod ffi {
    use std::ffi::{c_char, c_int, c_void};

    #[repr(C)]
    pub struct Item {
        pub tag: *const c_char,
        pub desc: *const c_char,
    }

    extern "C" {
        pub fn gt_init(backtitle: *const c_char) -> c_int;
        pub fn gt_end();
        pub fn gt_backtitle(text: *const c_char);
        pub fn gt_color(slot: c_int, fg: c_int, bg: c_int);
        pub fn gt_buttons(ok: *const c_char, cancel: *const c_char);
        pub fn gt_msgbox(title: *const c_char, text: *const c_char);
        pub fn gt_yesno(title: *const c_char, text: *const c_char) -> c_int;
        pub fn gt_live(title: *const c_char, update: extern "C" fn(*mut c_void) -> *const c_char, arg: *mut c_void, ms: c_int) -> c_int;
        pub fn gt_suspend();
        pub fn gt_resume();
        pub fn gt_menu(t: *const c_char, x: *const c_char, it: *const Item, n: c_int, sel: c_int) -> c_int;
        pub fn gt_radiolist(t: *const c_char, x: *const c_char, it: *const Item, n: c_int, sel: c_int) -> c_int;
        pub fn gt_checklist(t: *const c_char, x: *const c_char, it: *const Item, n: c_int, chk: *mut c_int) -> c_int;
        pub fn gt_input(t: *const c_char, x: *const c_char, buf: *mut c_char, size: usize) -> c_int;
        pub fn gt_password(t: *const c_char, x: *const c_char, buf: *mut c_char, size: usize) -> c_int;
        pub fn gt_textbox(title: *const c_char, text: *const c_char);
        pub fn gt_gauge(title: *const c_char, text: *const c_char, percent: c_int);
        pub fn gt_infobox(title: *const c_char, text: *const c_char);
    }
}

/// Terminal colors for [`Tui::color`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Black, Red, Green, Yellow, Blue, Magenta, Cyan, White,
    BrightBlack, BrightRed, BrightGreen, BrightYellow, BrightBlue, BrightMagenta, BrightCyan, BrightWhite,
}

/// Themeable parts of the UI, for [`Tui::color`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Root, Window, Border, Shadow, Title, Selected, Button, ButtonActive, Entry, Gauge,
}

/// Returned by [`Tui::new`] when there is no usable terminal (or one is already open).
#[derive(Debug)]
pub struct Error(&'static str);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Error {}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK: Once = Once::new();

/// Restore the terminal before the panic message is printed, so it stays readable.
fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            unsafe { ffi::gt_end() }
            prev(info)
        }));
    });
}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

/// Owned C strings plus the item array that points into them.
struct Items {
    _strs: Vec<CString>,
    raw: Vec<ffi::Item>,
}

fn items<'a>(rows: impl Iterator<Item = (&'a str, &'a str)>) -> Items {
    let mut strs = Vec::new();
    let mut raw = Vec::new();
    for (t, d) in rows {
        let (t, d) = (cs(t), cs(d));
        raw.push(ffi::Item { tag: t.as_ptr(), desc: d.as_ptr() });
        strs.push(t);
        strs.push(d); // moving a CString does not move its heap buffer
    }
    Items { _strs: strs, raw }
}

/// A handle to the terminal UI. Only one can exist at a time; dropping it
/// restores the terminal.
pub struct Tui {
    _not_send: PhantomData<*const ()>,
}

impl Tui {
    /// Start the UI. `backtitle` is shown in the top-left corner ("" for none).
    pub fn new(backtitle: &str) -> Result<Tui, Error> {
        if ACTIVE.swap(true, Ordering::SeqCst) {
            return Err(Error("goodtui: a Tui is already open"));
        }
        let bt = cs(backtitle);
        if unsafe { ffi::gt_init(if backtitle.is_empty() { std::ptr::null() } else { bt.as_ptr() }) } != 0 {
            ACTIVE.store(false, Ordering::SeqCst);
            return Err(Error("goodtui: no usable terminal"));
        }
        install_panic_hook();
        Ok(Tui { _not_send: PhantomData })
    }

    /// Change the back title.
    pub fn backtitle(&self, text: &str) {
        let t = cs(text);
        unsafe { ffi::gt_backtitle(t.as_ptr()) }
    }

    /// Re-theme part of the UI, e.g. `ui.color(Part::Root, Color::White, Color::Green)`.
    pub fn color(&self, part: Part, fg: Color, bg: Color) {
        unsafe { ffi::gt_color(part as c_int, fg as c_int, bg as c_int) }
    }

    /// Rename the buttons of the next dialog only:
    /// `ui.buttons("Select", "Finish").menu(...)`.
    pub fn buttons(&self, ok: &str, cancel: &str) -> &Self {
        let (o, c) = (cs(ok), cs(cancel));
        unsafe { ffi::gt_buttons(o.as_ptr(), c.as_ptr()) }
        self
    }

    /// Show a message with an <Ok> button. Long text scrolls.
    pub fn msgbox(&self, title: &str, text: &str) {
        let (t, x) = (cs(title), cs(text));
        unsafe { ffi::gt_msgbox(t.as_ptr(), x.as_ptr()) }
    }

    /// Ask a <Yes>/<No> question. Esc counts as no.
    pub fn yesno(&self, title: &str, text: &str) -> bool {
        let (t, x) = (cs(title), cs(text));
        unsafe { ffi::gt_yesno(t.as_ptr(), x.as_ptr()) != 0 }
    }

    /// Show a message that refreshes itself: `update` is called every `ms`
    /// milliseconds and returns the new text, or `None` to close the dialog.
    /// Returns `Some(true)` for <Ok>, `Some(false)` for <Cancel>/Esc and
    /// `None` if `update` closed it.
    pub fn live(&self, title: &str, ms: u32, update: impl FnMut() -> Option<String>) -> Option<bool> {
        struct State<F> {
            update: F,
            text: CString,
            panic: Option<Box<dyn std::any::Any + Send>>,
        }
        extern "C" fn call<F: FnMut() -> Option<String>>(arg: *mut c_void) -> *const c_char {
            let s = unsafe { &mut *(arg as *mut State<F>) };
            // A panic must not unwind through C; it continues below.
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (s.update)())) {
                Ok(Some(t)) => {
                    s.text = cs(&t);
                    s.text.as_ptr()
                }
                Ok(None) => std::ptr::null(),
                Err(p) => {
                    s.panic = Some(p);
                    std::ptr::null()
                }
            }
        }
        fn thunk<F: FnMut() -> Option<String>>(_: &State<F>) -> extern "C" fn(*mut c_void) -> *const c_char {
            call::<F>
        }
        let t = cs(title);
        let mut s = State { update, text: CString::default(), panic: None };
        let f = thunk(&s);
        let r = unsafe { ffi::gt_live(t.as_ptr(), f, (&raw mut s).cast(), ms as c_int) };
        if let Some(p) = s.panic.take() {
            std::panic::resume_unwind(p);
        }
        (r >= 0).then_some(r == 1)
    }

    /// Give the terminal back while `f` runs, e.g. for a program that asks
    /// for a password itself, then repaint the screen.
    pub fn suspend<R>(&self, f: impl FnOnce() -> R) -> R {
        struct Resume;
        impl Drop for Resume {
            fn drop(&mut self) {
                unsafe { ffi::gt_resume() }
            }
        }
        unsafe { ffi::gt_suspend() }
        let _resume = Resume;
        f()
    }

    /// Pick one row of `(tag, description)` pairs. Returns its index, or `None` if cancelled.
    pub fn menu<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str, rows: &[(T, D)], selected: usize) -> Option<usize> {
        let it = items(rows.iter().map(|(t, d)| (t.as_ref(), d.as_ref())));
        let (t, x) = (cs(title), cs(text));
        let r = unsafe { ffi::gt_menu(t.as_ptr(), x.as_ptr(), it.raw.as_ptr(), it.raw.len() as c_int, selected as c_int) };
        usize::try_from(r).ok()
    }

    /// Pick one row shown as (*) radio buttons. Returns its index, or `None`.
    pub fn radiolist<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str, rows: &[(T, D)], selected: usize) -> Option<usize> {
        let it = items(rows.iter().map(|(t, d)| (t.as_ref(), d.as_ref())));
        let (t, x) = (cs(title), cs(text));
        let r = unsafe { ffi::gt_radiolist(t.as_ptr(), x.as_ptr(), it.raw.as_ptr(), it.raw.len() as c_int, selected as c_int) };
        usize::try_from(r).ok()
    }

    /// Toggle rows of `(tag, description, initially_checked)` with Space.
    /// Returns the indices of the checked rows, or `None` if cancelled.
    pub fn checklist<T: AsRef<str>, D: AsRef<str>>(&self, title: &str, text: &str, rows: &[(T, D, bool)]) -> Option<Vec<usize>> {
        let it = items(rows.iter().map(|(t, d, _)| (t.as_ref(), d.as_ref())));
        let mut chk: Vec<c_int> = rows.iter().map(|r| r.2 as c_int).collect();
        let (t, x) = (cs(title), cs(text));
        let r = unsafe { ffi::gt_checklist(t.as_ptr(), x.as_ptr(), it.raw.as_ptr(), it.raw.len() as c_int, chk.as_mut_ptr()) };
        (r >= 0).then(|| chk.iter().enumerate().filter(|(_, &c)| c != 0).map(|(i, _)| i).collect())
    }

    fn entry(&self, f: unsafe extern "C" fn(*const c_char, *const c_char, *mut c_char, usize) -> c_int,
             title: &str, text: &str, default: &str) -> Option<String> {
        let mut buf = vec![0u8; 4096.max(default.len() + 1)];
        let d = default.replace('\0', "");
        buf[..d.len()].copy_from_slice(d.as_bytes());
        let (t, x) = (cs(title), cs(text));
        let ok = unsafe { f(t.as_ptr(), x.as_ptr(), buf.as_mut_ptr() as *mut c_char, buf.len()) };
        if ok == 0 {
            return None;
        }
        let s = CStr::from_bytes_until_nul(&buf).ok()?;
        Some(s.to_string_lossy().into_owned())
    }

    /// Ask for a line of text. Returns `None` if cancelled.
    pub fn input(&self, title: &str, text: &str, default: &str) -> Option<String> {
        self.entry(ffi::gt_input, title, text, default)
    }

    /// Like [`Tui::input`] but shows `*` for each character.
    pub fn password(&self, title: &str, text: &str) -> Option<String> {
        self.entry(ffi::gt_password, title, text, "")
    }

    /// Show long text (a file, a log, ...) in a scrollable viewer.
    pub fn textbox(&self, title: &str, text: &str) {
        let (t, x) = (cs(title), cs(text));
        unsafe { ffi::gt_textbox(t.as_ptr(), x.as_ptr()) }
    }

    /// Draw a progress bar and return immediately. Call again to update.
    pub fn gauge(&self, title: &str, text: &str, percent: u8) {
        let (t, x) = (cs(title), cs(text));
        unsafe { ffi::gt_gauge(t.as_ptr(), x.as_ptr(), percent as c_int) }
    }

    /// Draw a message and return immediately (e.g. "Please wait...").
    pub fn infobox(&self, title: &str, text: &str) {
        let (t, x) = (cs(title), cs(text));
        unsafe { ffi::gt_infobox(t.as_ptr(), x.as_ptr()) }
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        unsafe { ffi::gt_end() }
        ACTIVE.store(false, Ordering::SeqCst);
    }
}

/// What a [`Menu`] action wants to happen next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Show the menu again (the default).
    Stay,
    /// Close this menu.
    Back,
}

impl From<()> for Flow {
    fn from(_: ()) -> Flow {
        Flow::Stay
    }
}

type Action<'a> = Box<dyn FnMut(&Tui) -> Flow + 'a>;

/// A raspi-config style menu whose rows run closures. It loops until the
/// user picks the cancel button (or an action returns [`Flow::Back`]).
///
/// ```no_run
/// use goodtui::{Menu, Tui};
/// let ui = Tui::new("my tool").unwrap();
/// Menu::new("Configuration Tool")
///     .buttons("Select", "Finish")
///     .item("1 Hostname", "Set the hostname", |ui| {
///         if let Some(name) = ui.input("Hostname", "New hostname:", "") {
///             ui.msgbox("Hostname", &format!("Set to {name}"));
///         }
///     })
///     .submenu("2 Display", "Display settings",
///         Menu::new("Display").item("D1 Blanking", "Screen blanking", |ui| {
///             ui.yesno("Blanking", "Enable screen blanking?");
///         }))
///     .run(&ui);
/// ```
pub struct Menu<'a> {
    title: String,
    text: String,
    ok: String,
    cancel: String,
    entries: Vec<(String, String, Action<'a>)>,
}

impl<'a> Menu<'a> {
    /// A menu with <Select>/<Back> buttons.
    pub fn new(title: &str) -> Self {
        Menu { title: title.into(), text: String::new(), ok: "Select".into(), cancel: "Back".into(), entries: Vec::new() }
    }

    /// Text shown above the rows.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.into();
        self
    }

    /// Rename the buttons, e.g. `.buttons("Select", "Finish")` for a main menu.
    pub fn buttons(mut self, ok: &str, cancel: &str) -> Self {
        self.ok = ok.into();
        self.cancel = cancel.into();
        self
    }

    /// Add a row. The closure may return `()` or a [`Flow`].
    pub fn item<R: Into<Flow>>(mut self, tag: &str, desc: &str, mut action: impl FnMut(&Tui) -> R + 'a) -> Self {
        self.entries.push((tag.into(), desc.into(), Box::new(move |ui| action(ui).into())));
        self
    }

    /// Add a row that opens a nested menu.
    pub fn submenu(self, tag: &str, desc: &str, mut sub: Menu<'a>) -> Self {
        self.item(tag, desc, move |ui| sub.run(ui))
    }

    /// Show the menu until the user leaves it.
    pub fn run(&mut self, ui: &Tui) {
        let mut last = 0;
        loop {
            let rows: Vec<(&str, &str)> = self.entries.iter().map(|(t, d, _)| (t.as_str(), d.as_str())).collect();
            let Some(i) = ui.buttons(&self.ok, &self.cancel).menu(&self.title, &self.text, &rows, last) else {
                return;
            };
            last = i;
            if (self.entries[i].2)(ui) == Flow::Back {
                return;
            }
        }
    }
}
