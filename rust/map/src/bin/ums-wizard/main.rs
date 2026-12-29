#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
fn main() -> std::io::Result<()> {
    desktop::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("The native wizard requires Windows.");
    std::process::exit(2);
}
