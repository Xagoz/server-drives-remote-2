#!/usr/bin/env python3
"""A small raspi-config style tool in ~40 lines. Run: make python && python3 python/examples/demo.py"""
import os, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import goodtui as ui

app = ui.App("Device Configuration Tool (demo)", backtitle="libgoodtui demo")
settings = {"hostname": "goodbox", "services": ["ssh"]}


@app.action("1 Hostname", "Set the visible name for this device")
def hostname():
    name = ui.input("Please enter a hostname", title="Hostname", default=settings["hostname"])
    if name:
        settings["hostname"] = name
        ui.msgbox(f"Hostname is now {name!r}.")


@app.action("2 Services", "Enable or disable services")
def services():
    picked = ui.checklist({"ssh": "Secure shell server", "vnc": "Remote desktop",
                           "spi": "SPI interface", "i2c": "I2C interface"},
                          title="Services", text="Space toggles, Enter confirms.",
                          checked=settings["services"])
    if picked is not None:
        settings["services"] = picked


display = app.submenu("3 Display Options", "Configure display settings")


@display.action("D1 Resolution", "Set a specific screen resolution")
def resolution():
    ui.radiolist(["640x480", "1280x720", "1920x1080"], title="Resolution", default="1920x1080")


@display.action("D2 Blanking", "Enable/disable screen blanking")
def blanking():
    ui.yesno("Would you like to enable screen blanking?", title="Blanking")


@app.action("4 Update", "Update this tool to the latest version")
def update():
    for _ in ui.progress(range(40), "Downloading the latest version...", title="Update"):
        time.sleep(0.03)


app.run()
print("Final settings:", settings)
