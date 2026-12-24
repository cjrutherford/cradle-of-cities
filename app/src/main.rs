// Windows opens a console beside every program that does not say this.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    app::main();
}
