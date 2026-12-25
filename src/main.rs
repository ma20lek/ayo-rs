#![windows_subsystem = "windows"]

mod actions;
mod config;
mod lore;
mod providers;
mod screen;
mod speech;
mod ui;

fn main() {
    ui::run();
}
