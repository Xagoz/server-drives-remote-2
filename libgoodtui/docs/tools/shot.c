/* Shows one widget so make_screens.py can capture it. Not part of the library. */
#define _POSIX_C_SOURCE 200809L
#include <goodtui.h>
#include <string.h>
#include <time.h>

int main(int argc, char **argv)
{
    const char *w = argc > 1 ? argv[1] : "menu";
    gt_item main_items[] = {
        {"1 System Options",  "Configure system settings"},
        {"2 Display Options", "Configure display settings"},
        {"3 Services",        "Enable or disable services"},
        {"4 Update",          "Update this tool to the latest version"},
        {"5 About",           "Information about this tool"},
    };
    gt_item svc[] = {{"ssh", "Secure shell server"}, {"vnc", "Remote desktop"},
                     {"spi", "SPI interface"}, {"i2c", "I2C interface"}};
    gt_item res[] = {{"1", "640x480"}, {"2", "1280x720"}, {"3", "1920x1080"}};
    int on[4] = {1, 0, 0, 1};
    char buf[64] = "goodbox";

    gt_init("mybox v1.0");
    if (!strcmp(w, "theme")) {
        gt_color(GT_ROOT, GT_WHITE, GT_BLACK);
        gt_color(GT_SHADOW, GT_BLACK, GT_BLACK);
        gt_color(GT_SELECTED, GT_BLACK, GT_GREEN);
        gt_color(GT_BUTTON_ACTIVE, GT_BLACK, GT_GREEN);
        gt_color(GT_TITLE, GT_BLUE, GT_WHITE);
        gt_buttons("Select", "Finish");
        gt_menu("Device Configuration Tool", NULL, main_items, 5, 1);
    } else if (!strcmp(w, "menu")) {
        gt_buttons("Select", "Finish");
        gt_menu("Device Configuration Tool", NULL, main_items, 5, 1);
    } else if (!strcmp(w, "msgbox")) {
        gt_msgbox("Hostname", "The hostname has been changed to 'goodbox'.");
    } else if (!strcmp(w, "yesno")) {
        gt_yesno("Reboot", "Would you like to reboot now?");
    } else if (!strcmp(w, "input")) {
        gt_input("Hostname", "Please enter a hostname", buf, sizeof buf);
    } else if (!strcmp(w, "password")) {
        strcpy(buf, "hunter2");
        gt_password("Wi-Fi", "Please enter the passphrase", buf, sizeof buf);
    } else if (!strcmp(w, "checklist")) {
        gt_checklist("Services", "Space toggles, Enter confirms.", svc, 4, on);
    } else if (!strcmp(w, "radiolist")) {
        gt_radiolist("Resolution", "Choose a resolution:", res, 3, 2);
    } else if (!strcmp(w, "textbox")) {
        gt_textbox("License", "Permission is hereby granted, free of charge, to any person "
            "obtaining a copy of this software and associated documentation files, to deal in "
            "the Software without restriction.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT "
            "WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE "
            "WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND "
            "NONINFRINGEMENT.\n\nLine 7\nLine 8\nLine 9\nLine 10\nLine 11\nLine 12");
    } else if (!strcmp(w, "gauge") || !strcmp(w, "infobox")) {
        if (w[0] == 'g')
            gt_gauge("Update", "Downloading the latest version...", 62);
        else
            gt_infobox("Please wait", "Applying settings...");
        nanosleep(&(struct timespec){30, 0}, NULL);
    }
    return 0;
}
