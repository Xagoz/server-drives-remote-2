# Recipes

Short, copy-paste solutions to common problems. The examples are in Python. Each one ends with a note on how to do the same in C or Rust when that isn't obvious.

## Keep asking until the input is valid

```python
import goodtui as ui

def ask_port(default="8080"):
    value = default
    while True:
        value = ui.input("Port number (1-65535):", title="Port", default=value)
        if value is None:
            return None                       # cancelled
        if value.isdigit() and 1 <= int(value) <= 65535:
            return int(value)
        ui.msgbox(f"'{value}' is not a valid port.", title="Error")
```

The loop starts each new attempt with the user's last value, so they can fix a typo instead of typing everything again.

## Confirm a dangerous action

Rename the buttons so they describe what happens. "Erase" and "Keep" are clearer than "Yes" and "No":

```python
if ui.yesno("This will erase all settings. Continue?", title="Factory reset",
            yes="Erase", no="Keep"):
    factory_reset()
```

In C, use `gt_buttons("Erase", "Keep"); gt_yesno(...)`. In Rust, use `ui.buttons("Erase", "Keep").yesno(...)`.

## A menu that shows current values

`App` and `Menu` have fixed descriptions. If you want the menu to show the current settings, build the items each time around the loop with `menu()`:

```python
settings = {"hostname": "goodbox", "timezone": "UTC"}

while True:
    choice = ui.menu(
        [("1 Hostname", f"Currently: {settings['hostname']}"),
         ("2 Timezone", f"Currently: {settings['timezone']}")],
        title="Settings", ok="Change", cancel="Done")
    if choice is None:
        break
    key = "hostname" if choice.startswith("1") else "timezone"
    settings[key] = ui.input(f"New {key}:", default=settings[key]) or settings[key]
```

## Pick from things found at run time

The items don't have to be fixed. Here, the user picks a file from a directory:

```python
import os

files = sorted(f for f in os.listdir("/etc") if f.endswith(".conf"))
if not files:
    ui.msgbox("No .conf files found.")
else:
    name = ui.menu(files, title="Edit a config file", text="/etc")
```

Long lists scroll automatically, and the user can type a letter to jump to it.

## Run a command and show what happened

Capture the output, because a child process printing to the terminal would mess up the screen:

```python
import subprocess

def run(cmd, title):
    ui.infobox("Running: " + " ".join(cmd), title=title)
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        ui.textbox(result.stdout + result.stderr, title=f"{title} failed")
    return result.returncode == 0

if run(["ping", "-c", "3", "example.com"], "Network test"):
    ui.msgbox("The network is working.")
```

## Progress over a list of jobs

```python
import subprocess

packages = ["git", "vim", "htop"]
for i, pkg in enumerate(packages):
    ui.gauge(100 * i // len(packages), f"Installing {pkg}...", title="Install")
    subprocess.run(["apt-get", "install", "-y", pkg], capture_output=True)
ui.gauge(100, "Done.", title="Install")
```

If the text doesn't change from job to job, `for pkg in ui.progress(packages, "Installing..."):` is shorter.

## Show a file or long output

`textbox()` scrolls with the arrow keys, PgUp/PgDn and Home/End:

```python
with open("/etc/os-release") as f:
    ui.textbox(f.read(), title="/etc/os-release")
```

## A wizard with Back buttons

Each step returns `True` to move forward or `False` to go back. Cancelling the first step leaves the wizard.

```python
def ask_name(data):
    name = ui.input("Your name:", title="Step 1 of 3", default=data.get("name", ""),
                    cancel="Back")
    if name is None:
        return False
    data["name"] = name
    return True

def ask_services(data):
    picked = ui.checklist(["ssh", "vnc", "i2c"], title="Step 2 of 3",
                          checked=data.get("services", []), ok="Next", cancel="Back")
    if picked is None:
        return False
    data["services"] = picked
    return True

def confirm(data):
    return ui.yesno(f"Name: {data['name']}\nServices: {', '.join(data['services'])}"
                    "\n\nApply these settings?", title="Step 3 of 3", yes="Apply", no="Back")

def wizard():
    steps, data, i = [ask_name, ask_services, confirm], {}, 0
    while 0 <= i < len(steps):
        i += 1 if steps[i](data) else -1
    return data if i == len(steps) else None
```

## Use a dialog from a shell script

Dialogs draw on `/dev/tty`, not on stdout, so a script can capture what your tool prints. Call `end()` before printing:

```python
# pick-res.py
import sys
import goodtui as ui

mode = ui.radiolist(["640x480", "1280x720", "1920x1080"], title="Resolution")
ui.end()
if mode is None:
    sys.exit(1)
print(mode)
```

```sh
if mode=$(python3 pick-res.py); then
    echo "Setting resolution to $mode"
else
    echo "Cancelled"
fi
```

## Make it look different

```python
ui.color("root", ui.WHITE, ui.BLACK)        # black background
ui.color("selected", ui.BLACK, ui.GREEN)    # green highlight
```

See [Theming](../guide/theming.md) for all the parts you can color.
