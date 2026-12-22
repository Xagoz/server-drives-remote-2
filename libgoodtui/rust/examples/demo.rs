//! A small raspi-config style tool. Run: cargo run --example demo
use goodtui::{Menu, Tui};
use std::cell::RefCell;

fn main() {
    let hostname = RefCell::new(String::from("goodbox"));
    let ui = Tui::new("libgoodtui demo").expect("needs a terminal");

    Menu::new("Device Configuration Tool (demo)")
        .buttons("Select", "Finish")
        .item("1 Hostname", "Set the visible name for this device", |ui| {
            let current = hostname.borrow().clone();
            if let Some(name) = ui.input("Hostname", "Please enter a hostname", &current) {
                ui.msgbox("Hostname", &format!("Hostname is now '{name}'."));
                *hostname.borrow_mut() = name;
            }
        })
        .item("2 Services", "Enable or disable services", |ui| {
            let rows = [("ssh", "Secure shell server", true), ("vnc", "Remote desktop", false),
                        ("i2c", "I2C interface", false)];
            if let Some(on) = ui.checklist("Services", "Space toggles, Enter confirms.", &rows) {
                ui.msgbox("Services", &format!("{} service(s) enabled.", on.len()));
            }
        })
        .submenu("3 Display Options", "Configure display settings",
            Menu::new("Display Options")
                .item("D1 Resolution", "Set a specific screen resolution", |ui| {
                    let modes = [("1", "640x480"), ("2", "1280x720"), ("3", "1920x1080")];
                    ui.radiolist("Resolution", "Choose a resolution:", &modes, 2);
                })
                .item("D2 Blanking", "Enable/disable screen blanking", |ui| {
                    ui.yesno("Blanking", "Would you like to enable screen blanking?");
                }))
        .item("4 Update", "Update this tool to the latest version", |ui| {
            for p in (0..=100).step_by(5) {
                ui.gauge("Update", "Downloading the latest version...", p);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        })
        .run(&ui);

    drop(ui);
    println!("hostname = {}", hostname.borrow());
}
