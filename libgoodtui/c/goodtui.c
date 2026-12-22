/* libgoodtui - raspi-config style ncurses dialogs. See goodtui.h. */
#ifndef _XOPEN_SOURCE
#define _XOPEN_SOURCE 700
#endif
#define NCURSES_WIDECHAR 1
#include "goodtui.h"

#include <curses.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

enum { K_MSG, K_YESNO, K_LIVE, K_TEXT, K_MENU, K_RADIO, K_CHECK, K_INPUT, K_PASS };
#define TEXTBODY(k) ((k) <= K_TEXT)
#define ISLIST(k)   ((k) >= K_MENU && (k) <= K_CHECK)
#define ISINPUT(k)  ((k) >= K_INPUT)

static SCREEN *scr;
static FILE *tty;
static char *backtitle, *lab[2];
static int hooked;

static short theme[GT_NSLOTS][2] = {
    [GT_ROOT]          = {GT_WHITE, GT_BLUE},
    [GT_WINDOW]        = {GT_BLACK, GT_WHITE},
    [GT_BORDER]        = {GT_BLACK, GT_WHITE},
    [GT_SHADOW]        = {GT_BLACK, GT_BLACK},
    [GT_TITLE]         = {GT_BLACK, GT_WHITE},
    [GT_SELECTED]      = {GT_BRIGHT | GT_WHITE, GT_RED},
    [GT_BUTTON]        = {GT_BLACK, GT_WHITE},
    [GT_BUTTON_ACTIVE] = {GT_BRIGHT | GT_WHITE, GT_RED},
    [GT_ENTRY]         = {GT_BRIGHT | GT_WHITE, GT_BLUE},
    [GT_GAUGE]         = {GT_BRIGHT | GT_WHITE, GT_BLUE},
};
static attr_t at[GT_NSLOTS];

static void apply_theme(void)
{
    static const attr_t mono[GT_NSLOTS] = {
        [GT_TITLE] = A_BOLD, [GT_SELECTED] = A_REVERSE, [GT_BUTTON_ACTIVE] = A_REVERSE,
        [GT_ENTRY] = A_UNDERLINE, [GT_GAUGE] = A_REVERSE,
    };
    for (int i = 0; i < GT_NSLOTS; i++) {
        int fg = theme[i][0], bg = theme[i][1];
        if (!has_colors()) {
            at[i] = mono[i];
        } else if (COLORS >= 16) {
            init_pair(i + 1, fg, bg);
            at[i] = COLOR_PAIR(i + 1);
        } else {
            init_pair(i + 1, fg & 7, bg & 7);
            at[i] = COLOR_PAIR(i + 1) | ((fg & GT_BRIGHT) ? A_BOLD : 0);
        }
    }
}

/* ---- lifecycle -------------------------------------------------------- */

int gt_init(const char *bt)
{
    if (bt)
        gt_backtitle(bt);
    if (scr)
        return 0;
    const char *lc = setlocale(LC_CTYPE, NULL);
    if (!lc || !strcmp(lc, "C") || !strcmp(lc, "POSIX"))
        setlocale(LC_CTYPE, "");
    /* Use the terminal directly so `x=$(app)` and pipes still work. */
    tty = fopen("/dev/tty", "r+");
    scr = newterm(NULL, tty ? tty : stdout, tty ? tty : stdin);
    if (!scr) {
        if (tty)
            fclose(tty);
        tty = NULL;
        return -1;
    }
    set_term(scr);
    if (!hooked) {
        atexit(gt_end);
        hooked = 1;
    }
    if (has_colors())
        start_color();
    apply_theme();
    cbreak();
    noecho();
    nonl();
    keypad(stdscr, TRUE);
    curs_set(0);
    set_escdelay(25);
    return 0;
}

void gt_end(void)
{
    if (!scr)
        return;
    endwin();
    delscreen(scr);
    scr = NULL;
    if (tty)
        fclose(tty);
    tty = NULL;
}

void gt_suspend(void)
{
    if (!scr)
        return;
    def_prog_mode();
    endwin();
}

void gt_resume(void)
{
    if (!scr)
        return;
    reset_prog_mode();
    clearok(curscr, TRUE); /* whatever ran meanwhile left its output there */
    refresh();
}

static void setstr(char **dst, const char *s)
{
    free(*dst);
    *dst = s ? strdup(s) : NULL;
}

void gt_backtitle(const char *s) { setstr(&backtitle, s); }

void gt_buttons(const char *ok, const char *cancel)
{
    setstr(&lab[0], ok);
    setstr(&lab[1], cancel);
}

void gt_color(int slot, int fg, int bg)
{
    if (slot < 0 || slot >= GT_NSLOTS)
        return;
    theme[slot][0] = (short)fg;
    theme[slot][1] = (short)bg;
    if (scr)
        apply_theme();
}

static int ensure(void) { return scr ? 0 : gt_init(NULL); }

/* ---- UTF-8 text helpers ----------------------------------------------- */

/* Decode one char of s (n bytes available): returns bytes, *cw = columns. */
static int u8(const char *s, int n, int *cw)
{
    wchar_t wc;
    mbstate_t st;
    memset(&st, 0, sizeof st);
    size_t r = mbrtowc(&wc, s, (size_t)n, &st);
    if (r == 0 || r > (size_t)n) {
        *cw = 1;
        return 1;
    }
    int w = wcwidth(wc);
    *cw = w < 0 ? 1 : w;
    return (int)r;
}

static int strw(const char *s, int n)
{
    int w = 0, cw;
    if (!s)
        return 0;
    if (n < 0)
        n = (int)strlen(s);
    while (n > 0) {
        int b = u8(s, n, &cw);
        w += cw;
        s += b;
        n -= b;
    }
    return w;
}

/* Draw s (n bytes, -1 = all) at y,x using at most maxw columns. */
static int put(int y, int x, const char *s, int n, int maxw)
{
    int col = 0, cw;
    if (!s)
        return 0;
    if (n < 0)
        n = (int)strlen(s);
    move(y, x);
    while (n > 0) {
        int b = u8(s, n, &cw);
        if (col + cw > maxw)
            break;
        unsigned char c = (unsigned char)*s;
        if (c < 32 || c == 127)
            addch(' ');
        else if (b == 1 && c >= 0x80)
            addch('?');
        else
            addnstr(s, b);
        col += cw;
        s += b;
        n -= b;
    }
    return col;
}

typedef struct { const char *s; int n; } span;

/* Word-wrap t to width columns. Fills out[0..max) and returns line count. */
static int wrap(const char *t, int width, span *out, int max)
{
    int count = 0, cw;
    if (!t || !*t)
        return 0;
    if (width < 1)
        width = 1;
    for (const char *p = t;;) {
        const char *eol = strchr(p, '\n');
        if (!eol)
            eol = p + strlen(p);
        const char *ls = p;
        do {
            const char *q = ls, *brk = NULL, *end, *next;
            int w = 0;
            while (q < eol) {
                int b = u8(q, (int)(eol - q), &cw);
                if (w + cw > width)
                    break;
                if (*q == ' ')
                    brk = q;
                w += cw;
                q += b;
            }
            if (q >= eol)
                end = next = eol;
            else if (brk && brk > ls)
                end = brk, next = brk + 1;
            else
                end = next = (q == ls) ? q + u8(q, (int)(eol - q), &cw) : q;
            if (out && count < max)
                out[count] = (span){ls, (int)(end - ls)};
            count++;
            for (ls = next; ls < eol && *ls == ' ';)
                ls++;
        } while (ls < eol);
        if (!*eol)
            break;
        p = eol + 1;
    }
    return count;
}

static span *wrap_alloc(const char *t, int width, int *count)
{
    *count = wrap(t, width, NULL, 0);
    span *v = malloc(sizeof(span) * (size_t)(*count ? *count : 1));
    if (v)
        wrap(t, width, v, *count);
    else
        *count = 0;
    return v;
}

static int maxlinew(const char *t)
{
    int best = 0;
    for (const char *p = t; p && *p;) {
        const char *eol = strchr(p, '\n');
        int n = eol ? (int)(eol - p) : (int)strlen(p);
        int w = strw(p, n);
        if (w > best)
            best = w;
        if (!eol)
            break;
        p = eol + 1;
    }
    return best;
}

/* ---- drawing ---------------------------------------------------------- */

static void fill(int y, int x, int h, int w, attr_t a)
{
    for (int r = 0; r < h; r++)
        mvhline(y + r, x, ' ' | a, w);
}

static void draw_root(void)
{
    fill(0, 0, LINES, COLS, at[GT_ROOT]);
    if (backtitle) {
        attrset(at[GT_ROOT]);
        put(0, 1, backtitle, -1, COLS - 2);
    }
}

static int too_small(int maxiw, int maxh)
{
    if (maxiw >= 16 && maxh >= 7)
        return 0;
    attrset(at[GT_ROOT]);
    put(LINES / 2, 0, "Terminal too small", -1, COLS);
    return 1;
}

static void frame(int y, int x, int h, int w, const char *title)
{
    fill(y + 1, x + w, h, 1, at[GT_SHADOW]);
    fill(y + h, x + 1, 1, w, at[GT_SHADOW]);
    fill(y, x, h, w, at[GT_WINDOW]);
    chtype b = at[GT_BORDER];
    mvaddch(y, x, ACS_ULCORNER | b);
    mvhline(y, x + 1, ACS_HLINE | b, w - 2);
    mvaddch(y, x + w - 1, ACS_URCORNER | b);
    mvvline(y + 1, x, ACS_VLINE | b, h - 2);
    mvvline(y + 1, x + w - 1, ACS_VLINE | b, h - 2);
    mvaddch(y + h - 1, x, ACS_LLCORNER | b);
    mvhline(y + h - 1, x + 1, ACS_HLINE | b, w - 2);
    mvaddch(y + h - 1, x + w - 1, ACS_LRCORNER | b);
    if (title && *title) {
        int tw = strw(title, -1);
        if (tw > w - 6)
            tw = w - 6;
        int tx = x + (w - tw - 4) / 2;
        mvaddch(y, tx, ACS_RTEE | b);
        attrset(at[GT_TITLE]);
        addch(' ');
        put(y, tx + 2, title, -1, tw);
        addch(' ');
        addch(ACS_LTEE | b);
    }
}

static void buttons(int y, int x, int w, const char **lb, int nb, int focus)
{
    for (int i = 0; i < nb; i++) {
        int len = strw(lb[i], -1) + 2;
        int cx = x + (w * (2 * i + 1)) / (2 * nb) - len / 2;
        attrset(i == focus ? at[GT_BUTTON_ACTIVE] : at[GT_BUTTON]);
        mvaddch(y, cx, '<');
        put(y, cx + 1, lb[i], -1, w);
        addch('>');
    }
}

static void scrollbar(int y, int x, int h, int top, int total)
{
    int range = total - h, pos = range > 0 ? (h - 1) * top / range : 0;
    for (int r = 0; r < h; r++)
        mvaddch(y + r, x, (r == pos ? ACS_BLOCK : ACS_CKBOARD) | at[GT_WINDOW]);
}

/* ---- the dialog engine ------------------------------------------------- */

typedef struct {
    int kind;
    const char *title, *text;
    const gt_item *it;
    int n;
    int sel, radio; /* in: initial row, out: final row      */
    int *chk;       /* checklist working copy               */
    char *buf;      /* input working copy                   */
    size_t bsz;
    const char *(*update)(void *); /* live text */
    void *arg;
} D;

static int clampi(int v, int lo, int hi) { return v < lo ? lo : v > hi ? hi : v; }

/* Columns taken by the first n bytes of an input value. */
static int dw(const char *s, int n, int pass)
{
    if (!pass)
        return strw(s, n);
    int c = 0;
    for (int i = 0; i < n; i++)
        c += ((unsigned char)s[i] & 0xC0) != 0x80;
    return c;
}

/* Returns the button pressed (0 = ok, 1 = cancel), -1 if interrupted. */
static int run(D *d)
{
    const int k = d->kind, tb = TEXTBODY(k), lst = ISLIST(k), inp = ISINPUT(k);
    const char *lb[2] = {"Ok", "Cancel"};
    int nb = (k == K_MSG || k == K_TEXT) ? 1 : 2;
    if (k == K_YESNO)
        lb[0] = "Yes", lb[1] = "No";
    for (int i = 0; i < 2; i++)
        if (lab[i])
            lb[i] = lab[i];

    int sel = lst ? clampi(d->sel, 0, d->n - 1) : 0, top = 0, total = 0, m = 1;
    int focus = tb ? 0 : -1, cur = inp ? (int)strlen(d->buf) : 0, hs = 0, res = -1;
    int tagw = 0, descw = 0, mark = (k == K_RADIO || k == K_CHECK) ? 4 : 0;
    for (int i = 0; lst && i < d->n; i++) {
        tagw = clampi(strw(d->it[i].tag, -1), tagw, 1 << 20);
        descw = clampi(strw(d->it[i].desc, -1), descw, 1 << 20);
    }
    const int lw = lst ? mark + tagw + (descw ? 2 + descw : 0) : 0;

    for (;;) {
        int maxiw = COLS - 6, maxh = LINES - 3;
        if (k == K_LIVE && !(d->text = d->update(d->arg)))
            break;
        draw_root();
        if (too_small(maxiw, maxh)) {
            wint_t ch;
            int r = get_wch(&ch);
            if (r == ERR && k == K_LIVE)
                continue;
            if (r == ERR || (r == OK && ch == 27))
                break;
            continue;
        }

        /* --- layout --- */
        int nat = maxlinew(d->text);
        nat = nat > (k == K_TEXT ? maxiw : 70) ? (k == K_TEXT ? maxiw : 70) : nat;
        if (lst && lw + 2 > nat)
            nat = lw + 2;
        int bw = 0;
        for (int i = 0; i < nb; i++)
            bw += strw(lb[i], -1) + 6;
        if (bw > nat)
            nat = bw;
        if (strw(d->title, -1) + 6 > nat)
            nat = strw(d->title, -1) + 6;
        if (inp && nat < 40)
            nat = 40;
        if (nat < 24)
            nat = 24;
        int iw = nat < maxiw ? nat : maxiw, avail = maxh - 6, tn = 0, sep = 0, sb = 0, nl;
        span *ln;
        if (tb) {
            ln = wrap_alloc(d->text, iw, &nl);
            if (nl > avail) {
                free(ln);
                ln = wrap_alloc(d->text, iw - 2, &nl);
                sb = 1;
            }
            total = nl;
            m = clampi(nl, 1, avail);
        } else {
            ln = wrap_alloc(d->text, iw, &nl);
            tn = nl;
            sep = tn > 0;
            int want = lst ? (d->n > 0 ? d->n : 1) : 1, minb = want < 3 ? want : 3;
            m = want;
            if (tn + sep + m > avail)
                m = clampi(avail - tn - sep, minb, want);
            if (tn + sep + m > avail) {
                tn = avail - sep - m;
                if (tn <= 0)
                    tn = sep = 0;
            }
            sb = lst && d->n > m;
        }
        int h = tn + sep + m + 6, w = iw + 4;
        int y = 1 + (LINES - 2 - h) / 2, x = (COLS - w - 1) / 2;
        int bx = x + 2, by = y + 2 + tn + sep, cy = -1, cx = 0;
        frame(y, x, h, w, d->title);
        attrset(at[GT_WINDOW]);

        if (tb) {
            top = clampi(top, 0, total - m > 0 ? total - m : 0);
            for (int r = 0; r < m && top + r < total; r++)
                put(by + r, bx, ln[top + r].s, ln[top + r].n, iw - 2 * sb);
            if (sb)
                scrollbar(by, bx + iw - 1, m, top, total);
        } else {
            for (int r = 0; r < tn; r++)
                put(y + 2 + r, bx, ln[r].s, ln[r].n, iw);
        }
        free(ln);

        if (lst) {
            if (sel < top)
                top = sel;
            if (sel >= top + m)
                top = sel - m + 1;
            top = clampi(top, 0, d->n - m > 0 ? d->n - m : 0);
            int w2 = lw < iw - 2 * sb ? lw : iw - 2 * sb;
            int lx = bx + (iw - w2 - 2 * sb) / 2;
            for (int r = 0; r < m && top + r < d->n; r++) {
                int i = top + r, c = 0;
                attr_t a = i == sel ? at[GT_SELECTED] : at[GT_WINDOW];
                mvhline(by + r, lx, ' ' | a, w2);
                attrset(a);
                if (mark) {
                    int on = k == K_CHECK ? d->chk[i] : i == d->radio;
                    char mk[5];
                    snprintf(mk, sizeof mk, k == K_CHECK ? "[%c] " : "(%c) ", on ? '*' : ' ');
                    c = put(by + r, lx, mk, -1, w2);
                }
                put(by + r, lx + c, d->it[i].tag, -1, w2 - c);
                c += tagw + 2;
                if (c < w2)
                    put(by + r, lx + c, d->it[i].desc, -1, w2 - c);
            }
            if (sb)
                scrollbar(by, lx + w2 + 1, m, top, d->n);
        }

        if (inp) {
            int pass = k == K_PASS, len = (int)strlen(d->buf), ccol = dw(d->buf, cur, pass);
            if (ccol < hs)
                hs = ccol;
            if (ccol >= hs + iw)
                hs = ccol - iw + 1;
            mvhline(by, bx, ' ' | at[GT_ENTRY], iw);
            attrset(at[GT_ENTRY]);
            for (int col = 0, i = 0, cw, b; i < len; col += cw, i += b) {
                b = u8(d->buf + i, len - i, &cw);
                if (pass)
                    cw = 1;
                if (col >= hs && col + cw <= hs + iw) {
                    if (pass)
                        mvaddch(by, bx + col - hs, '*');
                    else
                        put(by, bx + col - hs, d->buf + i, b, cw);
                }
            }
            cy = by, cx = bx + ccol - hs;
        }

        buttons(y + h - 3, x, w, lb, nb, focus);
        if (cy >= 0 && focus < 0) {
            curs_set(1);
            move(cy, cx);
        } else {
            curs_set(0);
        }

        /* --- input --- */
        wint_t ch;
        int r = get_wch(&ch);
        if (r == ERR && k == K_LIVE)
            continue; /* time to refresh */
        if (r == ERR)
            break; /* interrupted (e.g. Ctrl-C under Python) */
        int fk = r == KEY_CODE_YES, len = inp ? (int)strlen(d->buf) : 0;
        if (fk && ch == KEY_RESIZE)
            continue;
        if (!fk && ch == 27) {
            res = nb - 1;
            break;
        }
        if ((!fk && ch == '\t') || (fk && ch == KEY_BTAB)) {
            int dir = fk ? -1 : 1;
            if (tb)
                focus = (focus + dir + nb) % nb;
            else
                focus = (focus + 1 + dir + nb + 1) % (nb + 1) - 1;
            continue;
        }
        if ((!fk && (ch == '\r' || ch == '\n')) || (fk && ch == KEY_ENTER)) {
            if (focus < 0 && k == K_RADIO)
                d->radio = sel;
            res = focus < 0 ? 0 : focus;
            break;
        }
        if (fk) {
            int page = m > 1 ? m - 1 : 1, delta = 0;
            switch (ch) {
            case KEY_UP:    delta = -1; break;
            case KEY_DOWN:  delta = 1; break;
            case KEY_PPAGE: delta = -page; break;
            case KEY_NPAGE: delta = page; break;
            case KEY_HOME:  delta = -(1 << 20); break;
            case KEY_END:   delta = 1 << 20; break;
            case KEY_LEFT:
            case KEY_RIGHT:
                if (inp && focus < 0) {
                    if (ch == KEY_LEFT)
                        while (cur > 0 && ((unsigned char)d->buf[--cur] & 0xC0) == 0x80) {}
                    else if (cur < len)
                        while (++cur < len && ((unsigned char)d->buf[cur] & 0xC0) == 0x80) {}
                } else if (focus < 0) {
                    focus = 0;
                } else {
                    focus = (focus + (ch == KEY_RIGHT ? 1 : -1) + nb) % nb;
                }
                break;
            case KEY_BACKSPACE:
            case KEY_DC:
                goto edit;
            }
            if (delta && lst) {
                sel = clampi(sel + delta, 0, d->n - 1);
                focus = -1;
            } else if (delta && tb) {
                top = clampi(top + delta, 0, total - m > 0 ? total - m : 0);
            } else if (delta && inp && focus < 0 && (ch == KEY_HOME || ch == KEY_END)) {
                cur = ch == KEY_HOME ? 0 : len;
            }
            continue;
        }
    edit:
        if (inp && focus < 0) {
            int bs = fk ? ch == KEY_BACKSPACE : (ch == 127 || ch == 8);
            int del = fk && ch == KEY_DC;
            if (bs || del) {
                int a = cur, b = cur;
                if (bs)
                    while (a > 0 && ((unsigned char)d->buf[--a] & 0xC0) == 0x80) {}
                else if (b < len)
                    while (++b < len && ((unsigned char)d->buf[b] & 0xC0) == 0x80) {}
                memmove(d->buf + a, d->buf + b, (size_t)(len - b + 1));
                cur = a;
            } else if (!fk && ch == 21) { /* Ctrl-U */
                d->buf[0] = 0;
                cur = 0;
            } else if (!fk && (ch == 1 || ch == 5)) { /* Ctrl-A / Ctrl-E */
                cur = ch == 1 ? 0 : len;
            } else if (!fk && ch >= 32) {
                char mb[16];
                mbstate_t st;
                memset(&st, 0, sizeof st);
                size_t nbytes = wcrtomb(mb, (wchar_t)ch, &st);
                if (nbytes != (size_t)-1 && (size_t)len + nbytes < d->bsz) {
                    memmove(d->buf + cur + nbytes, d->buf + cur, (size_t)(len - cur + 1));
                    memcpy(d->buf + cur, mb, nbytes);
                    cur += (int)nbytes;
                }
            }
            continue;
        }
        if (fk)
            continue;
        if (ch == ' ') {
            if (focus >= 0) {
                res = focus;
                break;
            }
            if (k == K_CHECK)
                d->chk[sel] = !d->chk[sel];
            if (k == K_RADIO)
                d->radio = sel;
        } else if (k == K_YESNO && (ch == 'y' || ch == 'Y' || ch == 'n' || ch == 'N')) {
            res = (ch == 'n' || ch == 'N');
            break;
        } else if (lst && ch < 128) { /* jump to the next row starting with ch */
            for (int j = 1; j <= d->n; j++) {
                int i = (sel + j) % d->n;
                const char *t = d->it[i].tag;
                if (t && (t[0] | 32) == ((int)ch | 32)) {
                    sel = i;
                    focus = -1;
                    break;
                }
            }
        }
    }
    curs_set(0);
    d->sel = sel;
    return res;
}

static int dialog(D *d)
{
    int r = ensure() ? -1 : run(d);
    gt_buttons(NULL, NULL); /* labels are one-shot */
    return r;
}

/* ---- public dialogs --------------------------------------------------- */

void gt_msgbox(const char *title, const char *text)
{
    D d = {.kind = K_MSG, .title = title, .text = text};
    dialog(&d);
}

void gt_textbox(const char *title, const char *text)
{
    D d = {.kind = K_TEXT, .title = title, .text = text};
    dialog(&d);
}

int gt_live(const char *title, const char *(*update)(void *), void *arg, int ms)
{
    if (!update) {
        gt_buttons(NULL, NULL);
        return -1;
    }
    D d = {.kind = K_LIVE, .title = title, .update = update, .arg = arg};
    if (!ensure())
        timeout(ms > 0 ? ms : 1000);
    int r = dialog(&d);
    if (scr)
        timeout(-1);
    return r < 0 ? -1 : r == 0;
}

int gt_yesno(const char *title, const char *text)
{
    D d = {.kind = K_YESNO, .title = title, .text = text};
    return dialog(&d) == 0;
}

static int pick(int kind, const char *title, const char *text,
                const gt_item *items, int n, int selected)
{
    if (!items || n <= 0) {
        gt_buttons(NULL, NULL);
        return -1;
    }
    D d = {.kind = kind, .title = title, .text = text, .it = items, .n = n,
           .sel = selected, .radio = (selected >= 0 && selected < n) ? selected : -1};
    if (dialog(&d) != 0)
        return -1;
    if (kind == K_MENU)
        return d.sel;
    return d.radio >= 0 ? d.radio : d.sel;
}

int gt_menu(const char *title, const char *text, const gt_item *items, int n, int selected)
{
    return pick(K_MENU, title, text, items, n, selected);
}

int gt_radiolist(const char *title, const char *text, const gt_item *items, int n, int selected)
{
    return pick(K_RADIO, title, text, items, n, selected);
}

int gt_checklist(const char *title, const char *text, const gt_item *items, int n, int *checked)
{
    if (!items || n <= 0) {
        gt_buttons(NULL, NULL);
        return -1;
    }
    int *c = calloc((size_t)n, sizeof *c), count = 0;
    if (!c)
        return -1;
    for (int i = 0; checked && i < n; i++)
        c[i] = checked[i] != 0;
    D d = {.kind = K_CHECK, .title = title, .text = text, .it = items, .n = n, .chk = c};
    int r = dialog(&d);
    if (r == 0) {
        for (int i = 0; i < n; i++) {
            count += c[i];
            if (checked)
                checked[i] = c[i];
        }
    }
    free(c);
    return r == 0 ? count : -1;
}

static int entry(int kind, const char *title, const char *text, char *buf, size_t size)
{
    if (!buf || size == 0) {
        gt_buttons(NULL, NULL);
        return 0;
    }
    char *b = malloc(size);
    if (!b)
        return 0;
    strncpy(b, buf, size - 1);
    b[size - 1] = 0;
    D d = {.kind = kind, .title = title, .text = text, .buf = b, .bsz = size};
    int ok = dialog(&d) == 0;
    if (ok)
        memcpy(buf, b, strlen(b) + 1);
    free(b);
    return ok;
}

int gt_input(const char *title, const char *text, char *buf, size_t size)
{
    return entry(K_INPUT, title, text, buf, size);
}

int gt_password(const char *title, const char *text, char *buf, size_t size)
{
    return entry(K_PASS, title, text, buf, size);
}

static void popup(const char *title, const char *text, int pct)
{
    if (ensure())
        return;
    int maxiw = COLS - 6, maxh = LINES - 3;
    draw_root();
    if (!too_small(maxiw, maxh)) {
        int nat = maxlinew(text), extra = pct >= 0 ? 2 : 0, tw = strw(title, -1) + 6;
        nat = nat > 70 ? 70 : nat;
        if (pct >= 0 && nat < 50)
            nat = 50;
        if (tw > nat)
            nat = tw;
        if (nat < 24)
            nat = 24;
        int iw = nat < maxiw ? nat : maxiw, nl;
        span *ln = wrap_alloc(text, iw, &nl);
        int tn = clampi(nl, 0, maxh - 4 - extra);
        int h = tn + 4 + extra, w = iw + 4;
        int y = 1 + (LINES - 2 - h) / 2, x = (COLS - w - 1) / 2, bx = x + 2;
        frame(y, x, h, w, title);
        attrset(at[GT_WINDOW]);
        for (int r = 0; r < tn; r++)
            put(y + 2 + r, bx, ln[r].s, ln[r].n, iw);
        free(ln);
        if (pct >= 0) {
            char label[8];
            int by = y + 3 + tn, len = snprintf(label, sizeof label, "%d%%", pct);
            int filled = iw * pct / 100, lx = (iw - len) / 2;
            for (int c = 0; c < iw; c++) {
                chtype ch = (c >= lx && c < lx + len) ? (chtype)label[c - lx] : ' ';
                mvaddch(by, bx + c, ch | (c < filled ? at[GT_GAUGE] : at[GT_WINDOW] | A_REVERSE));
            }
        }
    }
    curs_set(0);
    refresh();
}

void gt_gauge(const char *title, const char *text, int percent)
{
    popup(title, text, clampi(percent, 0, 100));
}

void gt_infobox(const char *title, const char *text) { popup(title, text, -1); }
