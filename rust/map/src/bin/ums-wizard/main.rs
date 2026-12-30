#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
fn main() -> std::io::Result<std::process::ExitCode> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg != "--smoke" && arg.to_string_lossy().starts_with("--"))
    {
        return Ok(ums_map::cli::main(true));
    }
    desktop::run()?;
    Ok(std::process::ExitCode::SUCCESS)
}
#[cfg(not(windows))]
fn main() {
    eprintln!("The native wizard requires Windows.");
    std::process::exit(2);
}
