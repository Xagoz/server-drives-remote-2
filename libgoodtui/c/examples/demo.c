#define _POSIX_C_SOURCE 200809L
/* A small raspi-config style tool written with libgoodtui.
 * Build: make examples && ./build/demo */
#include <goodtui.h>
#include <stdio.h>
#include <time.h>

static void display_menu(void)
{
    gt_item items[] = {
        {"D1 Resolution", "Set a specific screen resolution"},
        {"D2 Underscan",  "Remove black border around screen"},
        {"D3 Blanking",   "Enable/disable screen blanking"},
    };
    int last = 0, i;
    gt_buttons("Select", "Back");
    while ((i = gt_menu("Display Options", "", items, 3, last)) >= 0) {
        last = i;
        if (i == 0) {
            gt_item res[] = {{"1", "640x480"}, {"2", "1280x720"}, {"3", "1920x1080"}};
            int r = gt_radiolist("Resolution", "Choose a resolution:", res, 3, 2);
            if (r >= 0) {
                char msg[64];
                snprintf(msg, sizeof msg, "Resolution set to %s", res[r].desc);
                gt_msgbox("Resolution", msg);
            }
        } else {
            gt_yesno(items[i].tag, "Would you like to enable this?");
        }
        gt_buttons("Select", "Back");
    }
}

int main(void)
{
    gt_item items[] = {
        {"1 System Options",    "Configure system settings"},
        {"2 Display Options",   "Configure display settings"},
        {"3 Services",          "Enable or disable services"},
        {"4 Update",            "Update this tool to the latest version"},
        {"5 About",             "Information about this tool"},
    };
    char hostname[64] = "goodbox";
    int last = 0, i;

    gt_init("libgoodtui demo");
    for (;;) {
        gt_buttons("Select", "Finish");
        i = gt_menu("Device Configuration Tool (demo)", NULL, items, 5, last);
        if (i < 0)
            break;
        last = i;
        switch (i) {
        case 0:
            if (gt_input("Hostname", "Please enter a hostname", hostname, sizeof hostname))
                gt_msgbox("Hostname", hostname);
            break;
        case 1:
            display_menu();
            break;
        case 2: {
            gt_item svc[] = {{"ssh", "Secure shell server"}, {"vnc", "Remote desktop"},
                             {"spi", "SPI interface"}, {"i2c", "I2C interface"}};
            int on[4] = {1, 0, 0, 1};
            int n = gt_checklist("Services", "Space toggles, Enter confirms.", svc, 4, on);
            if (n >= 0) {
                char msg[32];
                snprintf(msg, sizeof msg, "%d service(s) enabled.", n);
                gt_msgbox("Services", msg);
            }
            break;
        }
        case 3:
            for (int p = 0; p <= 100; p += 5) {
                gt_gauge("Update", "Downloading the latest version...", p);
                nanosleep(&(struct timespec){0, 60000000}, NULL);
            }
            break;
        case 4:
            gt_textbox("About", "libgoodtui " GT_VERSION "\n\n"
                       "Dialogs that look like raspi-config, for C, Python and Rust.\n\n"
                       "Keys: arrows move, Tab switches between the list and the buttons, "
                       "Enter confirms, Esc goes back, Space toggles checkboxes, and typing "
                       "a letter jumps to the row whose tag starts with it.");
            break;
        }
    }
    gt_end();
    puts("Bye!");
    return 0;
}
