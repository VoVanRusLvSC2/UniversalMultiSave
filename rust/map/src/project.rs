//! Resolve one immutable build request. Only scalar options come from a
//! sibling manifest. All paths are derived from the chosen map.
use crate::components::invalid;
use crate::{bank_names, sources};
use serde_json::Value;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Options {
    pub id: String,
    pub players: Option<Vec<i32>>,
    pub basic: bool,
    pub components: bool,
    pub external: bool,
    pub mods: Vec<PathBuf>,
}

pub struct Project {
    pub source: PathBuf,
    /// Analysis-only Galaxy roots must never become game mod dependencies.
    pub source_roots: Vec<PathBuf>,
    pub target: PathBuf,
    pub author: PathBuf,
    pub id: String,
    pub title: String,
    pub players: Option<Vec<i32>>,
    pub editing: bool,
    pub repack: bool,
    pub basic: bool,
    pub components: bool,
    pub mods: Vec<PathBuf>,
}

fn valid_id(id: &str) -> io::Result<()> {
    bank_names(id)
        .map(|_| ())
        .ok_or_else(|| invalid("Choose a literal map ID of 1–48 letters, digits or underscores."))
}

pub fn manifest(source: &Path) -> io::Result<Option<Value>> {
    let meta = source.with_extension("ums-edit.json");
    if !source
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("SC2Map"))
        || !meta.is_file()
    {
        return Ok(None);
    }
    let bad = || invalid("Invalid UMS authoring settings.");
    let data: Value = serde_json::from_slice(&fs::read(meta)?).map_err(|_| bad())?;
    if data["schema"] != 1 {
        return Err(bad());
    }
    valid_id(data["id"].as_str().ok_or_else(bad)?)?;
    Ok(Some(data))
}

pub fn prepared(source: &Path) -> io::Result<bool> {
    let script = source.join("MapScript.galaxy");
    if !source.is_dir()
        || !script.is_file()
        || script.is_symlink()
        || !source.join("BankList.xml").is_file()
    {
        return Ok(false);
    }
    let mut buffer = Vec::new();
    fs::File::open(script)?
        .take(65536)
        .read_to_end(&mut buffer)?;
    let marker = b"libA55E0401_";
    Ok(buffer.windows(marker.len()).any(|s| s == marker))
}

fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё') || " ._()-".contains(c)
}

fn stem(source: &Path) -> io::Result<&str> {
    source
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid("Invalid map name."))
}

pub fn author(target: &Path) -> io::Result<PathBuf> {
    Ok(target.with_file_name(format!("{}_Edit.SC2Map", stem(target)?)))
}

fn reserved(path: &Path) -> io::Result<bool> {
    let edit = author(path)?;
    for item in [
        path.to_owned(),
        path.with_extension("tsv"),
        path.with_extension("ums-undo.zip"),
        edit.with_extension("ums-edit.json"),
        edit,
    ] {
        match fs::symlink_metadata(item) {
            Ok(_) => return Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

fn players(value: &Value) -> io::Result<Option<Vec<i32>>> {
    if value.is_null() {
        return Ok(None);
    }
    let bad = || invalid("Specify human slots from 1 to 15.");
    let list = value.as_array().ok_or_else(bad)?;
    if list.is_empty() {
        return Ok(None);
    }
    let values = list
        .iter()
        .map(|n| {
            n.as_i64()
                .and_then(|x| x.try_into().ok())
                .or_else(|| n.as_str()?.parse().ok())
                .ok_or_else(bad)
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Some(values))
}

impl Project {
    pub fn plan(input: &Path, opts: Options) -> io::Result<Self> {
        let mut source = std::path::absolute(input)?;
        if source
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("ComponentList.SC2Components"))
        {
            source.pop();
        }
        let info = fs::metadata(&source)?;
        if info.is_dir()
            && (source.parent().is_none() || !source.join("ComponentList.SC2Components").is_file())
        {
            return Err(invalid(
                "Choose ComponentList.SC2Components inside your editable map.",
            ));
        }
        let repack = !opts.components && prepared(&source)?;
        if repack
            && (!opts.id.is_empty()
                || opts.players.is_some()
                || !opts.mods.is_empty()
                || opts.external
                || opts.basic)
        {
            return Err(invalid(
                "To change settings, rebuild from the original or the Edit project.",
            ));
        }
        let data = manifest(&source)?;
        let editing = data.is_some();
        let data = data.unwrap_or(Value::Null);
        let name = stem(&source)?;
        let id = if !opts.id.is_empty() {
            opts.id
        } else {
            data["id"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| sources::default_id(name))
        };
        valid_id(&id)?;
        let players = match opts.players {
            Some(v) => Some(v),
            None => players(&data["players"])?,
        };
        if players
            .as_ref()
            .is_some_and(|v| v.is_empty() || v.iter().any(|n| !(1..=15).contains(n)))
        {
            return Err(invalid("Specify human slots from 1 to 15."));
        }
        let clean: String = name
            .chars()
            .map(|c| if allowed(c) { c } else { ' ' })
            .collect();
        let generated = clean.trim().chars().take(40).collect::<String>();
        let title = match data.get("title") {
            Some(Value::String(s))
                if (1..=40).contains(&s.chars().count()) && s.chars().all(allowed) =>
            {
                s.clone()
            }
            Some(_) => return Err(invalid("Invalid UMS map title.")),
            None if generated.is_empty() => id.clone(),
            None => generated,
        };
        let base = if repack {
            format!("{name}_Play")
        } else if editing {
            name.strip_suffix("_Edit").unwrap_or(name).into()
        } else {
            format!("{name}_UMS")
        };
        let mut target = source.with_file_name(format!("{base}.SC2Map"));
        if opts.components {
            for i in 2u64.. {
                if !reserved(&target)? {
                    break;
                }
                target = source.with_file_name(format!("{base}_{i}.SC2Map"));
            }
        }
        let author = if editing {
            source.clone()
        } else {
            author(&target)?
        };
        Ok(Self {
            source,
            target,
            author,
            id,
            title,
            players,
            editing,
            repack,
            basic: opts.basic,
            components: opts.components,
            mods: opts.mods,
            source_roots: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authoring_paths_and_ids() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Карта!.SC2Map");
        fs::write(&source, "").unwrap();
        let plan = Project::plan(&source, Options::default()).unwrap();
        assert_eq!(plan.title, "Карта");
        assert_eq!(plan.id, sources::default_id("Карта!"));
        fs::write(plan.target.with_extension("tsv"), "").unwrap();
        let other = Project::plan(
            &source,
            Options {
                components: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(other.target.file_name().unwrap(), "Карта!_UMS_2.SC2Map");
        fs::create_dir(&plan.author).unwrap();
        fs::write(plan.author.join("ComponentList.SC2Components"), "").unwrap();
        let path = plan.author.with_extension("ums-edit.json");
        fs::write(
            &path,
            r#"{"schema":1,"id":"Original","players":["1",3],"target":"../ignored"}"#,
        )
        .unwrap();
        let edit = Project::plan(&plan.author, Options::default()).unwrap();
        assert_eq!(edit.target, plan.target);
        assert_eq!(edit.id, "Original");
        assert_eq!(edit.players, Some(vec![1, 3]));
        fs::write(path, r#"{"schema":1,"id":"Original","players":[16]}"#).unwrap();
        assert!(Project::plan(&plan.author, Options::default()).is_err());
    }
}
