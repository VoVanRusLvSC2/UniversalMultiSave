//! Standalone Windows map operations. No Python or GUI process is started.
mod linkage;
use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use ums_map::build::{self, Environment};
use ums_map::project::{Options, Project};

const USAGE:&str="ums-map --prepare <editable.SC2Map> (--basic | --expanded) [--compiler-data <folder>] [--runtime <UniversalMultiSave.SC2Mod>] [--id <id>]\n\
ums-map --coverage <editable.SC2Map> [--audit-all [--tree <new.html>]] [--compiler-data <trusted ums_scenario>] [--dependency <folder>]...\n\
ums-map --compile-handlers <editable.SC2Map> [--compiler-data <trusted ums_scenario>] [--dependency <folder>]...\n\
ums-map --check-startup <expanded.SC2Map>\n\
ums-map --repack <UMS component directory>\n\
ums-map --remove <game.SC2Map> [--backup <recovery.zip>]\n\
Archive operations accept --adapter <sc2-mcp-archive.exe>.\n\
Basic builds add world checkpoints only. Experimental --expanded requires a complete native field plan.";

#[derive(PartialEq, Eq)]
enum Operation {
    Coverage,
    Handlers,
    CheckStartup,
    Prepare,
    Repack,
    Remove,
}

fn run() -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    let mut args = env::args_os().skip(1);
    let mut action = None;
    let mut backup = None;
    let mut adapter = None;
    let mut runtime = None;
    let mut id = None;
    let mut basic = false;
    let mut expanded = false;
    let mut data = None;
    let mut audit = false;
    let mut tree = None;
    let mut dependencies = Vec::new();
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some(
                op @ ("--remove" | "--prepare" | "--repack" | "--compile-handlers" | "--coverage"
                | "--check-startup"),
            ) if action.is_none() => {
                let mode = match op {
                    "--compile-handlers" => Operation::Handlers,
                    "--coverage" => Operation::Coverage,
                    "--check-startup" => Operation::CheckStartup,
                    "--remove" => Operation::Remove,
                    "--repack" => Operation::Repack,
                    _ => Operation::Prepare,
                };
                action = Some((mode, std::path::absolute(args.next().ok_or_else(invalid)?)?));
            }
            Some("--tree") if tree.is_none() => {
                tree = Some(std::path::absolute(args.next().ok_or_else(invalid)?)?);
            }
            Some("--audit-all") if !audit => audit = true,
            Some("--compiler-data") if data.is_none() => {
                data = Some(std::path::absolute(args.next().ok_or_else(invalid)?)?);
            }
            Some("--dependency") => {
                dependencies.push(PathBuf::from(args.next().ok_or_else(invalid)?));
            }
            Some("--backup") if backup.is_none() => {
                backup = Some(PathBuf::from(args.next().ok_or_else(invalid)?))
            }
            Some("--adapter") if adapter.is_none() => {
                adapter = Some(std::path::absolute(args.next().ok_or_else(invalid)?)?)
            }
            Some("--runtime") if runtime.is_none() => {
                runtime = Some(std::path::absolute(args.next().ok_or_else(invalid)?)?)
            }
            Some("--basic") if !basic => basic = true,
            Some("--expanded") if !expanded => expanded = true,
            Some("--id") if id.is_none() => {
                id = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .filter(|s| !s.is_empty())
                        .ok_or_else(invalid)?,
                )
            }
            Some("--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(invalid()),
        }
    }
    let (mode, source) = action.ok_or_else(invalid)?;
    if (tree.is_some() && !audit)
        || (basic && expanded)
        || (basic || expanded) != (mode == Operation::Prepare)
        || (mode != Operation::Prepare && (id.is_some() || runtime.is_some()))
        || (audit && mode != Operation::Coverage)
        || ((data.is_some() || !dependencies.is_empty())
            && !expanded
            && !matches!(mode, Operation::Coverage | Operation::Handlers))
        || (backup.is_some() && mode != Operation::Remove)
    {
        return Err(invalid());
    }
    let exe = env::current_exe()?;
    let adapter =
        adapter.unwrap_or_else(|| exe.with_file_name("packer").join("sc2-mcp-archive.exe"));
    if mode == Operation::Handlers {
        let data = data.unwrap_or_else(|| exe.with_file_name("ums_scenario"));
        let project = Project::plan(
            &source,
            Options {
                mods: dependencies,
                ..Default::default()
            },
        )?;
        let base = exe.parent().ok_or_else(invalid)?.to_owned();
        return std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let module =
                    ums_map::coverage::handlers::compile(&project, &adapter, &data, &base)?;
                serde_json::to_writer(std::io::stdout().lock(), &module.artifact())?;
                Ok(())
            })?
            .join()
            .map_err(|_| io::Error::other("Handler compiler failed"))?;
    }
    if mode == Operation::Coverage {
        let data = data.unwrap_or_else(|| exe.with_file_name("ums_scenario"));
        let base = exe.parent().ok_or_else(invalid)?;
        let inspect = |root: &std::path::Path| -> io::Result<serde_json::Value> {
            let report = ums_map::coverage::standalone(root, &data, base, dependencies, audit)?;
            if let Some(output) = tree {
                if output
                    .parent()
                    .ok_or_else(invalid)?
                    .canonicalize()?
                    .starts_with(root.canonicalize()?)
                {
                    return Err(io::Error::other("Choose a tree report outside the map."));
                }
                ums_map::tree::write(root, &report, &output)?;
            }
            Ok(report)
        };
        let report = if source.is_dir() {
            inspect(&source)?
        } else {
            // The archive adapter compares pre/post extraction inventories.
            // Keep the staging folder private and discard it before reporting.
            let temp = tempfile::tempdir()?;
            let folder = temp.path().join("input.SC2Map");
            ums_map::archive::stage(&source, &folder, &adapter)?;
            inspect(&folder)?
        };
        serde_json::to_writer(std::io::stdout().lock(), &report)?;
        return Ok(());
    }
    if mode == Operation::CheckStartup {
        linkage::check(&source, &adapter)?;
        println!("Verified GUI and Galaxy startup in {}", source.display());
        return Ok(());
    }
    let runtime = runtime.unwrap_or_else(|| exe.with_file_name("UniversalMultiSave.SC2Mod"));
    let storage: PathBuf = env::var_os("LOCALAPPDATA")
        .or_else(|| env::var_os("HOME"))
        .ok_or_else(|| io::Error::other("No application data directory"))?
        .into();
    let storage = storage.join("UniversalMultiSave");
    let result = if mode == Operation::Remove {
        ums_map::export::clean_copy(&source, backup.as_deref(), &storage, &adapter)?
    } else {
        let options = Options {
            basic,
            mods: dependencies,
            id: id.unwrap_or_default(),
            ..Default::default()
        };
        let plan = Project::plan(&source, options)?;
        if mode == Operation::Repack && !plan.repack {
            return Err(io::Error::other(
                "Choose a prepared UMS gameplay component folder.",
            ));
        }
        let env = Environment {
            adapter: &adapter,
            storage: &storage,
            runtime: &runtime,
        };
        if expanded {
            if plan.repack {
                return Err(io::Error::other(
                    "Choose an editable source for Expanded compilation",
                ));
            }
            let data = data.unwrap_or_else(|| exe.with_file_name("ums_scenario"));
            let native = ums_map::coverage::handlers::native::Native {
                adapter: &adapter,
                data: &data,
                base: exe.parent().ok_or_else(invalid)?,
            };
            std::thread::scope(|s| {
                std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(s, || build::run(&plan, env, &native))?
                    .join()
                    .map_err(|_| io::Error::other("Expanded compiler failed"))?
            })?
        } else {
            build::run(&plan, env, &ums_map::basic::Basic)?
        }
    };
    println!("{}", result.display());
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
