//! Plan actor hooks against the original map and each lifted worker as one
//! ownership domain. Keep hook installation transactional across both scripts.
use crate::{
    frames::registrations::patch, keys::fingerprint, positions::Positions, source::ScalarText, Kind,
};
use std::collections::{BTreeMap, BTreeSet};

pub type Names = BTreeSet<String>;
pub type Host = (usize, String, String);
pub type Hook = (usize, String);
pub struct Origin {
    pub key: String,
    pub write: Hook,
    pub covered: bool,
    pub host: Option<Host>,
}
pub struct Evidence {
    pub positions: Positions,
    pub origins: Vec<Origin>,
    pub hooks: Vec<Hook>,
    pub invalid: Names,
}
pub struct Update {
    pub source: String,
    pub runtime: String,
    pub proven: Names,
    pub conditional: Names,
    /// Set only when an actual table write caused ActorTable to be installed.
    pub table_journal: bool,
}

/// Whitespace around a call does not determine ownership. String literals
/// and commented-out calls in a second include do not make it an owner.
pub fn provider(source: &str) -> bool {
    const NAMES: [&str; 3] = [
        "libNtve_gf_ActorLastCreated",
        "ActorFromDoodad",
        "ActorSend",
    ];
    NAMES.iter().any(|name| source.contains(name))
        && crate::tokens(source)
            .any(|t| t.is_ok_and(|t| t.kind == Kind::Name && NAMES.contains(&t.text)))
}

/// Templates must follow an actual library include, never a lookalike
/// inside a block comment. Return a scalar offset before the first edit.
fn include_end(source: &str) -> Option<usize> {
    let mut previous = false;
    for item in crate::tokens(source) {
        let t = item.ok()?;
        if previous && t.kind == Kind::String && t.text.starts_with("\"TriggerLibs/") {
            return Some(t.end);
        }
        previous = t.text == "include";
    }
    None
}

struct Changes {
    source: String,
    edits: Vec<(usize, usize, String)>,
}
impl Changes {
    fn new(
        source: String,
        info: Evidence,
        candidates: &Names,
        targets: &mut Names,
        conditional: &mut Names,
    ) -> Result<Self, String> {
        let mut writes = BTreeMap::new();
        let mut add = |pos: usize, original: String, new: String| -> Result<(), String> {
            let pair = (original, new);
            if writes.get(&pos).is_some_and(|earlier| *earlier != pair) {
                return Err("Conflicting visual constructor edits".into());
            }
            writes.insert(pos, pair);
            Ok(())
        };
        for origin in info.origins {
            if !candidates.contains(&origin.key) {
                continue;
            }
            if !origin.covered {
                conditional.insert(origin.key.clone());
            }
            targets.insert(origin.key);
            let (pos, name) = origin.write;
            let hooked = format!("UMSV47_{name}");
            add(pos, name, hooked)?;
            if let Some((pos, name, placed)) = origin.host {
                add(pos, name, placed)?;
            }
        }
        for (pos, name) in info.hooks {
            let hooked = format!("UMSV47_{name}");
            add(pos, name, hooked)?;
        }
        let view = ScalarText::new(&source);
        let len = source.chars().count();
        let mut edits = vec![];
        for (pos, (name, new)) in writes {
            let start = info.positions.scalar(pos);
            let end = start.saturating_add(name.chars().count());
            if end > len || view.slice(start, end) != name {
                return Err("Invalid visual constructor source range".into());
            }
            edits.push((start, end, new));
        }
        Ok(Self { source, edits })
    }
}

/// These SDK actions send messages inside NativeLib, outside the two
/// documents that Recovery observes. Replace only the callee so that a
/// random angle or a nested actor factory is evaluated exactly once.
/// A shadow in either document makes the name unsafe in both.
fn visual_actions(map: &mut Changes, workers: &mut Changes) -> Result<(), String> {
    let targets = [
        ("libNtve_gf_MakeModelFaceAngle", 2),
        ("libNtve_gf_PlayAnimation", 5),
        ("libNtve_gf_ClearAnimation", 2),
    ];
    let mut blocked = Names::new();
    let mut sites = vec![];
    for (doc, text) in [&map.source, &workers.source].into_iter().enumerate() {
        if !targets.iter().any(|(name, _)| text.contains(name)) {
            continue;
        }
        let syntax = crate::calls::Syntax::parse(text)?;
        for call in syntax.calls("libNtve_gf_") {
            let Some((name, arity)) = targets.iter().find(|(name, _)| *name == call.name) else {
                continue;
            };
            let prev = call.index.checked_sub(1).map(|p| syntax.items[p].text);
            if !matches!(prev, Some(";" | "{" | "}" | ")" | "else"))
                || call.spans.len() != *arity
                || syntax.items.get(call.after).is_none_or(|t| t.text != ";")
            {
                blocked.insert((*name).to_owned());
                continue;
            }
            // Placed doodads and unit models have independent replay code.
            if matches!(
                syntax.items[call.index + 2].text,
                "ActorFromDoodad" | "libNtve_gf_MainActorofUnit"
            ) {
                continue;
            }
            sites.push((doc, call.start, *name));
        }
    }
    for (doc, at, name) in sites {
        if !blocked.contains(name) {
            let edits = if doc == 0 {
                &mut map.edits
            } else {
                &mut workers.edits
            };
            edits.push((at, at + name.len(), format!("UMSV47_{name}")));
        }
    }
    Ok(())
}

pub fn rewrite(
    source: String,
    runtime: String,
    mut candidates: Names,
    map: Evidence,
    workers: Evidence,
) -> Result<Option<Update>, String> {
    let Some(offset) = include_end(&source) else {
        return Ok(None);
    };
    candidates.retain(|name| !map.invalid.contains(name) && !workers.invalid.contains(name));
    let mut proven = Names::new();
    let mut conditional = Names::new();
    let mut script = Changes::new(source, map, &candidates, &mut proven, &mut conditional)?;
    let mut generated = Changes::new(runtime, workers, &candidates, &mut proven, &mut conditional)?;
    if proven.is_empty() {
        return Ok(None);
    }
    visual_actions(&mut script, &mut generated)?;
    let mut hooks = galaxy!("ActorOwners").to_owned();
    let table_journal = proven.remove("@table");
    if table_journal {
        hooks.push('\n');
        hooks += galaxy!("ActorTable");
    }
    proven.retain(|name| !conditional.contains(name));
    script.edits.push((offset, offset, format!("\n{hooks}\n")));
    Ok(Some(Update {
        source: patch(&script.source, script.edits)?,
        runtime: patch(&generated.source, generated.edits)?,
        proven,
        conditional,
        table_journal,
    }))
}

pub type Recipe = (String, usize, usize, usize);
pub struct Batch {
    pub field: String,
    pub counter: String,
    pub store: String,
    pub recipes: Vec<Recipe>,
}
pub struct Installation {
    pub source: String,
    pub module: String,
    pub prefix: String,
    pub field: String,
}
impl Batch {
    /// A separate script must not write the grid or its counter. A read of
    /// the size is harmless, including a read in generated field capture.
    pub fn conflicts(&self, source: &str) -> bool {
        if ![&self.field, &self.store, &self.counter]
            .iter()
            .any(|name| source.contains(*name))
        {
            return false;
        }
        let Ok(parsed) = crate::calls::Syntax::parse(source) else {
            return true;
        };
        let tokens = &parsed.items;
        for (i, t) in tokens.iter().enumerate() {
            if t.kind != Kind::Name {
                continue;
            }
            if t.text == self.field || t.text == self.store {
                return true;
            }
            if t.text != self.counter {
                continue;
            }
            if tokens.get(i + 1).is_none_or(|t| t.text != "[") {
                return true;
            }
            let mut end = parsed.closes[i + 1] + 1;
            while tokens.get(end).is_some_and(|t| t.text == ")") {
                end += 1;
            }
            // The token stream keeps comparisons intact, but emits += as
            // two tokens and <<= as "<" followed by "<=".
            let at = |n: usize| tokens.get(n).map(|t| t.text);
            if matches!(
                (at(end), at(end + 1)),
                (Some("="), _)
                    | (
                        Some("+" | "-" | "*" | "/" | "%" | "&" | "|" | "^"),
                        Some("=")
                    )
                    | (Some("<"), Some("<="))
                    | (Some(">"), Some(">="))
                    | (Some("+"), Some("+"))
                    | (Some("-"), Some("-"))
            ) {
                return true;
            }
        }
        false
    }

    pub fn install(
        &self,
        source: &str,
        positions: &Positions,
        zones: usize,
        width: usize,
    ) -> Result<Option<Installation>, String> {
        if self.recipes.is_empty()
            || self.recipes.len() > 256
            || self
                .recipes
                .iter()
                .any(|(_, zone, n, _)| *zone >= zones || *n == 0 || *n > width)
        {
            return Ok(None);
        }
        let name = format!("umsB47_{}", &fingerprint(source)[..14]);
        let mut edits = vec![];
        let mut checks = vec![];
        let mut calls = vec![];
        let view = ScalarText::new(source);
        let count = &self.counter;
        let length = source.chars().count();
        for (i, (function, z, n, end)) in self.recipes.iter().enumerate() {
            let index = i + 1;
            let at = positions.scalar(*end);
            if at >= length || view.slice(at, at + 1) != "}" {
                return Err("Invalid decoration batch span".into());
            }
            checks.push(format!(
                "    if (zone=={z} && recipe=={index}) {{ return {n}; }}"
            ));
            calls.push(format!(
                "    if (recipe=={index}) {{ {function}(); return; }}"
            ));
            edits.push((
                at,
                at,
                format!("    {name}Recipe[{z}][{count}[{z}]-{n}]={index};\n"),
            ));
        }
        edits.push((0, 0, format!("int[{zones}][{width}] {name}Recipe;\n")));
        let module = galaxy!("ActorBatches")
            .replace("@zones", &zones.to_string())
            .replace("@width", &width.to_string())
            .replace("@name", &name)
            .replace("@field", &self.field)
            .replace("@count", count)
            .replace("@size", &checks.join("\n"))
            .replace("@create", &calls.join("\n"));
        Ok(Some(Installation {
            source: patch(source, edits)?,
            module,
            prefix: name,
            field: format!("{}[][]", self.field),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foreign_references_are_tokens_and_counter_reads_are_allowed() {
        let batch = Batch {
            field: "models".into(),
            counter: "counts".into(),
            store: "Register".into(),
            recipes: vec![],
        };
        for src in [
            "void F(){counts[0]=1;}",
            "void F(){counts[1]+=1;}",
            "void F(){counts[1]<<=1;}",
            "void F(){Register (0,a);}",
            "void F(){G(counts);}",
            "void F(){(counts[0])=0;}",
        ] {
            assert!(batch.conflicts(src), "{src}");
        }
        for src in [
            "int F(){return counts[0];}",
            "// models[2][1]",
            "string info=\"Register\";",
            "void RegisterAll(){}",
        ] {
            assert!(!batch.conflicts(src), "{src}");
        }
    }

    #[test]
    fn library_journal_follows_the_proven_write_even_when_no_actor_fields_remain() {
        let include = "include \"TriggerLibs/NativeLib\"\nvoid F(){DataTableSetActor(true,key,a);}";
        let evidence = |source: &str| Evidence {
            positions: Positions::new(source),
            origins: Vec::new(),
            hooks: Vec::new(),
            invalid: Names::new(),
        };
        let mut library = evidence(include);
        library.origins.push(Origin {
            key: "@table".into(),
            write: (
                include.find("DataTableSetActor").unwrap(),
                "DataTableSetActor".into(),
            ),
            covered: true,
            host: None,
        });
        let result = rewrite(
            include.into(),
            String::new(),
            Names::from(["@table".into()]),
            library,
            evidence(""),
        )
        .unwrap()
        .unwrap();
        assert!(result.proven.is_empty() && result.conditional.is_empty());
        assert!(result.table_journal);
        assert!(result.source.contains("void UMSV47_DataTableSetActor("));
        assert!(result
            .source
            .contains("UMSV47_DataTableSetActor(true,key,a)"));
    }

    #[test]
    fn typed_actions_keep_evaluation_order_and_respect_cross_document_shadows() {
        fn script(src: &str) -> Changes {
            Changes {
                source: src.into(),
                edits: vec![],
            }
        }
        let mut a = script(
            r#"// 😀 libNtve_gf_PlayAnimation(a,b,c,d,e);
void T() {
    libNtve_gf_MakeModelFaceAngle /* angle */ (GetActor(), Random());
    libNtve_gf_PlayAnimation(a,b,c,d,e);
    libNtve_gf_PlayAnimation(ActorFromDoodad(site),b,c,d,e);
    libNtve_gf_ClearAnimation(a,b);
}"#,
        );
        let mut b = script(
            r#"void libNtve_gf_ClearAnimation(actor a,string n) {}
void F(){libNtve_gf_PlayAnimation(Get(), "x","y", Flags(), Delay());}"#,
        );
        visual_actions(&mut a, &mut b).unwrap();
        let body = patch(&a.source, a.edits).unwrap();
        assert_eq!(body.matches("UMSV47_").count(), 2);
        assert!(body
            .contains("UMSV47_libNtve_gf_MakeModelFaceAngle /* angle */ (GetActor(), Random())"));
        assert!(body.contains("UMSV47_libNtve_gf_PlayAnimation(a,b,c,d,e);"));
        assert!(!body.contains("UMSV47_libNtve_gf_ClearAnimation"));
        let worker = patch(&b.source, b.edits).unwrap();
        assert!(
            worker.contains(r#"UMSV47_libNtve_gf_PlayAnimation(Get(), "x","y", Flags(), Delay())"#)
        );
        let mut wrong = script("void F(){libNtve_gf_MakeModelFaceAngle(a);}");
        let mut valid = script("void G(){libNtve_gf_MakeModelFaceAngle(a,b);}");
        visual_actions(&mut wrong, &mut valid).unwrap();
        assert!(wrong.edits.is_empty() && valid.edits.is_empty());
    }

    #[test]
    fn hooks_require_a_real_include_and_a_unique_source() {
        assert_eq!(include_end("/*\ninclude \"TriggerLibs/Fake\"\n*/"), None);
        assert!(provider(
            "void F(){ActorSend /* comment */ (u,\"Destroy\");}"
        ));
        assert!(!provider("string label=\"ActorSend\";"));
    }
}
