//! Build in a private sibling directory. The host provides the remaining
//! scenario compiler and a cancellable progress listener. Only publication
//! may write outside the staging directory.
use crate::components::invalid;
use crate::evidence::Snapshot;
use crate::project::Project;
use crate::{archive, embed, mods, pack, publish, recovery, sources};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct Environment<'a> {
    pub adapter: &'a Path,
    pub storage: &'a Path,
    pub runtime: &'a Path,
}

pub trait Compiler {
    fn progress(&self, stage: &str) -> io::Result<()>;
    fn compile(
        &self,
        project: &Project,
        input: &Path,
        output: &Path,
        revision: &str,
    ) -> io::Result<()>;
    fn library(&self, path: &Path) -> io::Result<String> {
        embed::library(&crate::xml::read(path)?)
    }
}

fn append(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().append(true).open(path)?;
    #[cfg(windows)]
    let text = text.replace('\n', "\r\n");
    file.write_all(text.as_bytes())
}

pub fn pack_game(
    root: &Path,
    work: &Path,
    adapter: &Path,
    progress: impl Fn(&str) -> io::Result<()>,
) -> io::Result<PathBuf> {
    progress("Packing SC2Map")?;
    let required = ["mapinfo", "mapscript.galaxy", "componentlist.sc2components"].map(String::from);
    let (game, tree) = pack::pack(root, work, adapter, &required)?;
    progress("Verifying packed map")?;
    let check = work.join("Check.SC2Map");
    archive::stage(&game, &check, adapter)?;
    pack::verify(&tree, &check)?;
    Ok(game)
}

pub fn run(project: &Project, env: Environment<'_>, host: &impl Compiler) -> io::Result<PathBuf> {
    let parent = project
        .source
        .parent()
        .ok_or_else(|| invalid("Invalid source location"))?;
    let work = tempfile::Builder::new().prefix("ums-").tempdir_in(parent)?;
    let dir = work.path();
    let input = dir.join("Source.SC2Map");
    host.progress("Reading map")?;
    archive::stage(&project.source, &input, env.adapter)?;
    if project.repack {
        let game = pack_game(&input, dir, env.adapter, |s| host.progress(s))?;
        host.progress(crate::wizard::PUBLISH)?;
        return publish::publish(
            &game,
            &project.target,
            &project.source.with_extension("ums-undo.zip"),
            &project.source.with_extension("tsv"),
            env.storage,
        );
    }

    // Snapshot the clean edit tree before the compiler adds load_UMS.
    let edit = dir.join("Edit.SC2Map");
    archive::copy_tree(&input, &edit)?;
    mods::link(&edit, &project.mods)?;
    host.progress("Connecting the library")?;
    let revision = sources::revision(&input)?;
    let result = dir.join("Result.SC2Map");
    let report = result.with_extension("tsv");
    host.compile(project, &input, &result, &revision)?;
    host.progress("Embedding runtime")?;
    let lib = host.library(&env.runtime.join("Triggers"))?;
    embed::install(&result, env.runtime, &lib)?;
    sources::verify_embedded(&result, &fs::read_to_string(&report)?)?;
    let mut audit = String::new();
    for name in mods::link(&result, &project.mods)? {
        audit.push_str(&format!(
            "LocalMod\t1\t{name}\tRequired in the game Mods folder\n"
        ));
    }
    audit.push_str(&Snapshot::capture(&edit)?.record("Edit"));
    audit.push_str(&Snapshot::capture(&result)?.record("Game"));
    append(&report, &audit)?;
    let undo = dir.join("undo.zip");
    host.progress("Creating recovery archive")?;
    recovery::write(&edit, &result, &undo)?;
    if project.components {
        host.progress(crate::wizard::PUBLISH)?;
        publish_components(project, &edit, &result, &report, &undo)
    } else {
        let game = pack_game(&result, dir, env.adapter, |s| host.progress(s))?;
        host.progress(crate::wizard::PUBLISH)?;
        publish::publish(&game, &project.target, &undo, &report, env.storage)
    }
}

// A component build exposes several siblings. On failure roll back only
// completed moves, returning each item to the owned temporary directory.
fn publish_components(
    project: &Project,
    edit: &Path,
    game: &Path,
    report: &Path,
    undo: &Path,
) -> io::Result<PathBuf> {
    let mut moves = Vec::new();
    if !project.basic {
        let name = project
            .author
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| invalid("Invalid edit folder name"))?;
        append(
            report,
            &format!("Authoring\t{name}\tEdit this source and rebuild with UMS Setup.\n"),
        )?;
        if !project.editing {
            let settings = edit.with_extension("ums-edit.json");
            let payload = serde_json::json!({"schema":1,"id":project.id,"title":project.title,"players":project.players});
            fs::write(&settings, serde_json::to_vec_pretty(&payload)?)?;
            moves.push((settings, project.author.with_extension("ums-edit.json")));
            moves.push((edit.to_owned(), project.author.clone()));
        }
    }
    moves.push((
        undo.to_owned(),
        project.target.with_extension("ums-undo.zip"),
    ));
    moves.push((report.to_owned(), project.target.with_extension("tsv")));
    moves.push((game.to_owned(), project.target.clone()));
    for (i, (from, to)) in moves.iter().enumerate() {
        if let Err(e) = move_new(from, to) {
            for (prev, new) in moves[..i].iter().rev() {
                fs::rename(new, prev)?;
            }
            return Err(e);
        }
    }
    Ok(project.target.clone())
}

pub(crate) fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                to.display().to_string(),
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    if from.is_dir() {
        fs::rename(from, to)
    } else {
        let mut staged = tempfile::TempPath::try_from_path(from)?;
        staged.disable_cleanup(true);
        staged.persist_noclobber(to).map_err(|e| e.error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Options;
    #[test]
    fn concurrent_publication_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Sample.SC2Map");
        fs::write(&source, b"original").unwrap();
        let plan = Project::plan(
            &source,
            Options {
                components: true,
                ..Default::default()
            },
        )
        .unwrap();
        let edit = dir.path().join("edit");
        let game = dir.path().join("result");
        let undo = dir.path().join("undo");
        let report = dir.path().join("report");
        fs::create_dir(&edit).unwrap();
        fs::create_dir(&game).unwrap();
        fs::write(&report, "report").unwrap();
        fs::write(&undo, "undo").unwrap();
        fs::write(&plan.target, "published").unwrap();
        assert!(publish_components(&plan, &edit, &game, &report, &undo).is_err());
        assert_eq!(fs::read(&plan.target).unwrap(), b"published");
        assert!(edit.exists() && undo.exists() && report.exists() && game.exists());
        assert!(!plan.author.exists() && !plan.author.with_extension("ums-edit.json").exists());
    }
}
