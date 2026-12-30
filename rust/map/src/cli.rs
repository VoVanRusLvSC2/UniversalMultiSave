//! Standalone Windows map operations. No Python or GUI process is started.
use crate::build::{self, Environment};
use crate::linkage;
use crate::project::{Options, Project};
use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE:&str="ums-map --prepare <editable.SC2Map> (--basic | --expanded) [--compiler-data <folder>] [--runtime <UniversalMultiSave.SC2Mod>] [--id <id>] [--components] [--players <slots>] [--dependency <folder>]... [--local-mod <installed.SC2Mod>]...\n\
ums-map --coverage <editable.SC2Map> [--audit-all [--tree <new.html>]] [--compiler-data <trusted ums_scenario>] [--dependency <folder>]...\n\
ums-map --compile-handlers <editable.SC2Map> [--compiler-data <trusted ums_scenario>] [--dependency <folder>]...\n\
ums-map --compare-reports <reference.tsv> <candidate.tsv>\n\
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

fn run(wizard: bool, args: impl Iterator<Item = std::ffi::OsString>) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, USAGE);
    let mut args = args.peekable();
    if args.peek().is_some_and(|s| s == "--compare-reports") {
        args.next();
        let before = args.next().ok_or_else(invalid)?;
        let after = args.next().ok_or_else(invalid)?;
        if args.next().is_some() {
            return Err(invalid());
        }
        let reference = std::fs::read_to_string(before)?;
        let candidate = std::fs::read_to_string(after)?;
        let result = crate::report_diff::compare(&reference, &candidate)?;
        serde_json::to_writer(std::io::stdout().lock(), &result)?;
        return Ok(());
    }
    let mut components = false;
    let mut mods = Vec::new();
    let mut slots = None;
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
            Some("--local-mod") => {
                mods.push(std::path::absolute(args.next().ok_or_else(invalid)?)?)
            }
            Some("--components") if !components => components = true,
            Some("--players") if slots.is_none() => {
                let input = args
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or_else(invalid)?;
                slots = Some(crate::wizard::slots(&input)?.ok_or_else(invalid)?);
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
    // The historical setup wizard defaults to Expanded. The standalone
    // CLI continues requiring an explicit choice between both modes.
    if wizard && mode == Operation::Prepare && !basic {
        expanded = true;
    }
    if (tree.is_some() && !audit)
        || (basic && expanded)
        || (basic || expanded) != (mode == Operation::Prepare)
        || (mode != Operation::Prepare
            && (id.is_some()
                || runtime.is_some()
                || slots.is_some()
                || components
                || !mods.is_empty()))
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
        let mut project = Project::plan(&source, Options::default())?;
        project.source_roots = dependencies;
        let base = exe.parent().ok_or_else(invalid)?.to_owned();
        return std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let module = crate::coverage::handlers::compile(&project, &adapter, &data, &base)?;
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
            let report = crate::coverage::standalone(root, &data, base, dependencies, audit)?;
            if let Some(output) = tree {
                if output
                    .parent()
                    .ok_or_else(invalid)?
                    .canonicalize()?
                    .starts_with(root.canonicalize()?)
                {
                    return Err(io::Error::other("Choose a tree report outside the map."));
                }
                crate::tree::write(root, &report, &output)?;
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
            crate::archive::stage(&source, &folder, &adapter)?;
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
        crate::export::clean_copy(&source, backup.as_deref(), &storage, &adapter)?
    } else {
        let options = Options {
            basic,
            mods,
            components,
            players: slots,
            external: !dependencies.is_empty(),
            id: id.unwrap_or_default(),
        };
        let mut plan = Project::plan(&source, options)?;
        plan.source_roots = dependencies;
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
            let native = crate::coverage::handlers::native::Native {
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
            build::run(&plan, env, &crate::basic::Basic)?
        }
    };
    println!("{}", result.display());
    Ok(())
}

pub fn main(wizard: bool) -> ExitCode {
    match run(wizard, env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn error(wizard: bool, args: &[&str]) -> io::Error {
        run(wizard, args.iter().map(OsString::from)).unwrap_err()
    }

    #[test]
    fn only_wizard_defaults_to_expanded() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("unavailable.SC2Map");
        let args = ["--prepare", path.to_str().unwrap()];
        assert_eq!(error(false, &args).kind(), io::ErrorKind::InvalidInput);
        assert_eq!(error(true, &args).kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn reject_conflicting_requests_before_reading_any_map() {
        for args in [
            &["--remove", "map", "--components"][..],
            &["--prepare", "map", "--basic", "--expanded"],
            &["--coverage", "map", "--local-mod", "mod"],
            &["--prepare", "map", "--basic", "--dependency", "dir"],
            &["--check-startup", "map", "--players", "1"],
            &["--compare-reports", "old", "new", "--remove", "map"],
        ] {
            for wizard in [true, false] {
                assert_eq!(
                    error(wizard, args).kind(),
                    io::ErrorKind::InvalidInput,
                    "{args:?}"
                );
            }
        }
    }
}
