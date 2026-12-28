//! Standalone removal for Windows. No Python or GUI process is started.
use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str =
    "ums-map --remove <game.SC2Map> [--backup <recovery.zip>] [--adapter <sc2-mcp-archive.exe>]";

fn run() -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    let mut args = env::args_os().skip(1);
    let mut source = None;
    let mut backup = None;
    let mut adapter = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--remove") if source.is_none() => {
                source = Some(PathBuf::from(args.next().ok_or_else(invalid)?))
            }
            Some("--backup") if backup.is_none() => {
                backup = Some(PathBuf::from(args.next().ok_or_else(invalid)?))
            }
            Some("--adapter") if adapter.is_none() => {
                adapter = Some(PathBuf::from(args.next().ok_or_else(invalid)?))
            }
            Some("--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(invalid()),
        }
    }
    let source = std::path::absolute(source.ok_or_else(invalid)?)?;
    let adapter = match adapter {
        Some(path) => std::path::absolute(path)?,
        None => env::current_exe()?
            .with_file_name("packer")
            .join("sc2-mcp-archive.exe"),
    };
    let storage = env::var_os("LOCALAPPDATA")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("UniversalMultiSave");
    let clean = ums_map::export::clean_copy(&source, backup.as_deref(), &storage, &adapter)?;
    println!("{}", clean.display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
