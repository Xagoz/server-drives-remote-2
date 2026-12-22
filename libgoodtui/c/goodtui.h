/*
 * libgoodtui - raspi-config style ncurses dialogs, designed for humans.
 *
 *   #include <goodtui.h>
 *
 *   gt_item items[] = { {"1", "Network"}, {"2", "Display"} };
 *   int choice = gt_menu("Setup", "Pick something:", items, 2, 0);
 *   gt_end();
 *
 * Every dialog sizes itself, centers itself and handles terminal resizes.
 * Curses is started automatically by the first dialog and stopped at exit
 * (or by gt_end()).  All strings are UTF-8 and are copied when needed, so
 * temporaries are fine.  Not thread-safe: call from one thread.
 */
#ifndef GOODTUI_H
#define GOODTUI_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define GT_VERSION "0.1.0"

/* One row of a menu / radiolist / checklist. desc may be NULL. */
typedef struct {
    const char *tag;
    const char *desc;
} gt_item;

/* Colors for gt_color(). Add GT_BRIGHT for the bright variant. */
enum { GT_BLACK, GT_RED, GT_GREEN, GT_YELLOW, GT_BLUE, GT_MAGENTA, GT_CYAN, GT_WHITE, GT_BRIGHT = 8 };

/* Themeable parts of the screen. */
enum {
    GT_ROOT,          /* background and back title  */
    GT_WINDOW,        /* dialog body and text       */
    GT_BORDER,        /* dialog frame               */
    GT_SHADOW,        /* drop shadow                */
    GT_TITLE,         /* title in the top border    */
    GT_SELECTED,      /* highlighted list row       */
    GT_BUTTON,        /* <Button>                   */
    GT_BUTTON_ACTIVE, /* focused <Button>           */
    GT_ENTRY,         /* text input field           */
    GT_GAUGE,         /* filled part of a gauge     */
    GT_NSLOTS
};

/* --- lifecycle (optional: dialogs call gt_init themselves) ------------ */
int  gt_init(const char *backtitle);      /* 0 on success, -1 if no terminal */
void gt_end(void);                        /* restore the terminal; safe to call twice */
void gt_backtitle(const char *text);      /* text in the top-left corner, NULL for none */
/* Give the terminal back for a while, e.g. to run a program that asks
 * something itself, then repaint. Does nothing if the UI is not running. */
void gt_suspend(void);
void gt_resume(void);
void gt_color(int slot, int fg, int bg);  /* e.g. gt_color(GT_ROOT, GT_WHITE, GT_GREEN) */

/* Rename the two buttons of the NEXT dialog only (NULL = keep default).
 * e.g. gt_buttons("Select", "Finish") before a main menu. */
void gt_buttons(const char *ok, const char *cancel);

/* --- dialogs ---------------------------------------------------------- */

/* Message with an <Ok> button. Long text becomes scrollable. */
void gt_msgbox(const char *title, const char *text);

/* <Yes>/<No> question. Returns 1 for yes, 0 for no/Esc. */
int  gt_yesno(const char *title, const char *text);

/* Pick one row. Returns its index, or -1 if cancelled. */
int  gt_menu(const char *title, const char *text,
             const gt_item *items, int n, int selected);

/* Pick one row, shown as (*) radio buttons. Returns index or -1. */
int  gt_radiolist(const char *title, const char *text,
                  const gt_item *items, int n, int selected);

/* Toggle rows with Space. checked[] (n ints, may be NULL) holds the initial
 * state and receives the result. Returns how many are checked, -1 if
 * cancelled (checked[] is then left untouched). */
int  gt_checklist(const char *title, const char *text,
                  const gt_item *items, int n, int *checked);

/* Message that refreshes itself. update(arg) is called every ms milliseconds
 * and returns the text to show (it must stay valid until the next call), or
 * NULL to close the dialog. Returns 1 for <Ok>, 0 for <Cancel>/Esc, -1 if
 * update returned NULL. */
int  gt_live(const char *title, const char *(*update)(void *arg), void *arg, int ms);

/* Text entry. buf holds the initial value and receives the result.
 * Returns 1 on Ok, 0 if cancelled (buf untouched). */
int  gt_input(const char *title, const char *text, char *buf, size_t size);
int  gt_password(const char *title, const char *text, char *buf, size_t size);

/* Scrollable viewer for long text (file contents, logs, licenses...). */
void gt_textbox(const char *title, const char *text);

/* Non-blocking: draw and return immediately. Call again to update. */
void gt_gauge(const char *title, const char *text, int percent);
void gt_infobox(const char *title, const char *text);

#ifdef __cplusplus
}
#endif
#endif
