//! Cleanup-only actor arrays have no observable identity once destroyed.
//! Check every use before clearing a slot, including reads in lifted workers.
//! A copied reference, identity test or dynamic index keeps the normal codec.
use super::{
    handles::{ident, once, Tree},
    pipeline::Field,
    Phase, Plan,
};
use crate::{
    frames::registrations::patch,
    packed::{tokens, Words},
};
use std::{collections::BTreeMap, ops::Range};

pub const TAG: &str = "CleanupActor58\tactor\t";
pub const CODE: &str = galaxy!("CleanupActors58");
const END: &str = "UMSV58_End";
const SEND: &str = "UMSV47_ActorSend";
const LAST: &str = "libNtve_gf_ActorLastCreated";

fn index(w: Words) -> bool {
    match w {
        [s] => ident(s) || s.parse::<usize>().is_ok(),
        [base, ".", member] => ident(base) && ident(member),
        _ => false,
    }
}

// Walk backwards through immediate transforms of the same last-created
// actor. Do not follow a cursor over a branch, a helper, or a yield.
fn factory(tree: &Tree, mut pos: usize) -> Option<u8> {
    let w = tree.w;
    loop {
        if pos < 3 || w[pos - 2..pos] != [")", ";"] {
            return None;
        }
        let open = tree.pairs[pos - 2];
        if open < 2 || !matches!(w[open - 2], "{" | ";" | "}") {
            return None;
        }
        let args = &w[open + 1..pos - 2];
        match w[open - 1] {
            SEND => {
                let [LAST, "(", ")", ",", "libNtve_gf_SetHeight" | "libNtve_gf_SetScale", "(", numbers @ .., ")"] =
                    args
                else {
                    return None;
                };
                if numbers.is_empty()
                    || numbers
                        .iter()
                        .any(|n| !matches!(*n, "," | "-") && n.parse::<f64>().is_err())
                {
                    return None;
                }
                pos = open - 1;
            }
            name => {
                let [link, ",", point @ ..] = args else {
                    return None;
                };
                if !link.starts_with('"') || link.len() < 3 || point.is_empty() {
                    return None;
                }
                return match name {
                    "UMSV47_libNtve_gf_CreateActorAtPoint" => Some(1),
                    "UMSV47_libNtve_gf_CreateModelAtPoint" => Some(2),
                    _ => None,
                };
            }
        }
    }
}

struct Proof {
    kind: u8,
    writes: usize,
    // Token index of each callee and the side-effect-free lvalue to clear.
    releases: Vec<(usize, String)>,
}
impl Proof {
    fn line(&self, path: &str, width: &str) -> String {
        format!(
            "{TAG}{path}\t{width}\t{}\t{}\t{}",
            self.kind,
            self.writes,
            self.releases.len()
        )
    }
}

fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let w = tree.w;
    let mut uses = tree.uses(path, "actor", skip, index)?.into_iter();
    let mut kind = None;
    let mut writes = 0;
    let mut releases = vec![];
    while let Some((i, end)) = uses.next() {
        if w.get(end..end + 5) == Some(&["=", LAST, "(", ")", ";"]) {
            let k = factory(tree, i)?;
            if kind.replace(k).is_some_and(|prior| prior != k) {
                return None;
            }
            writes += 1;
            continue;
        }
        let (call, after) = if tree.packed {
            let (rhs, after) = uses.next()?;
            if !matches!(w[i - 1], "{" | "}" | ";")
                || rhs != end + 3
                || w[end..rhs] != ["=", END, "("]
                || w[i..end] != w[rhs..after]
            {
                return None;
            }
            (end + 1, after)
        } else {
            if i < 3 || !matches!(w[i - 3], "{" | "}" | ";") || w[i - 2..i] != [SEND, "("] {
                return None;
            }
            (i - 2, end)
        };
        let close = tree.pairs[call + 1];
        if after >= close
            || w.get(close + 1) != Some(&";")
            || !matches!(
                &w[after..close],
                [",", "\"Destroy Immediate\"" | "\"Destroy\""]
                    | [",", "libNtve_gf_Destroy", "(", ")"]
            )
        {
            return None;
        }
        releases.push((call, w[i..end].concat()));
    }
    if releases.is_empty() {
        return None;
    }
    Some(Proof {
        kind: kind?,
        writes,
        releases,
    })
}

pub fn lower(
    fields: &[Field],
    tracked: &[String],
    docs: &mut [&mut String],
) -> Result<BTreeMap<String, (u8, String)>, String> {
    let mut result = BTreeMap::new();
    if tracked.is_empty() {
        return Ok(result);
    }
    let mut edits = vec![vec![]; docs.len()];
    let mut w = vec![];
    let mut locations = vec![];
    for (doc, s) in docs.iter().enumerate() {
        for t in crate::tokens(s.as_str().trim_start_matches('\u{feff}')) {
            let t = t.map_err(|e| e.to_string())?;
            let bom = usize::from(s.starts_with('\u{feff}'));
            locations.push((doc, t.start + bom, t.end + bom));
            w.push(t.text);
        }
    }
    if !w.contains(&END) {
        return Ok(result);
    }
    let tree = Tree::new(&w, false)?;
    for f in fields.iter().filter(|f| f.kind == "actor") {
        let path = &f.path;
        let [(axis, width)] = f.axes.as_slice() else {
            continue;
        };
        if axis != "i0" || !path.ends_with("[i0]") || !tracked.contains(&path.replace("[i0]", "[]"))
        {
            continue;
        }
        let Some(p) = prove(&tree, path, &[]) else {
            continue;
        };
        result.insert(path.clone(), (p.kind, p.line(path, width)));
        for (i, lvalue) in p.releases {
            let (doc, start, end) = locations[i];
            edits[doc].push((start, end, format!("{lvalue}={END}")));
        }
    }
    for (src, edits) in docs.iter_mut().zip(edits) {
        if !edits.is_empty() {
            **src = patch(src, edits)?;
        }
    }
    Ok(result)
}

pub fn verify<'a>(
    words: Words,
    rows: &[String],
    includes: impl Iterator<Item = &'a str>,
) -> Result<(), String> {
    let proofs = rows
        .iter()
        .filter_map(|s| s.strip_prefix(TAG))
        .collect::<Vec<_>>();
    if proofs.is_empty() && !words.contains(&"UMSV58_Capture") {
        return Ok(());
    }
    if proofs.is_empty()
        || words.iter().filter(|&&s| s == "UMSV58_Capture").count() != proofs.len() + 1
    {
        return Err("Missing or orphaned effect capture".into());
    }
    once(words, CODE)?;
    once(words, galaxy!("ActorState"))?;
    let mut all = words.to_vec();
    for file in includes {
        all.extend(tokens(file.trim_start_matches('\u{feff}'))?)
    }
    once(&all, galaxy!("ActorOwners"))?;
    let tree = Tree::new(&all, true)?;
    let mut plan = Plan {
        expanded: true,
        ..Default::default()
    };
    let mut releases = 0;
    for proof in proofs {
        let cols = proof.split('\t').collect::<Vec<_>>();
        let &[path, width, kind, _, _] = cols.as_slice() else {
            return Err("Invalid effect proof".into());
        };
        let k = kind.parse::<u8>().map_err(|e| e.to_string())?;
        if !matches!(k, 1 | 2)
            || !width.parse::<usize>().is_ok_and(|n| n > 0)
            || !path.ends_with("[i0]")
            || !plan.visual_paths.insert(path.replace("[i0]", "[]"))
            || !rows
                .iter()
                .any(|r| r.starts_with(&format!("Supported\tactor\t{path}\t")))
        {
            return Err(format!("Conflicting effect proof {path}"));
        }
        plan.cleanup_actors.insert(path.into(), k);
        let mut skip = vec![];
        for phase in [Phase::Save, Phase::Restore] {
            let row = plan.row(path, "actor", vec![("i0".into(), width.into())], phase)?;
            let stmt = plan.statement(&row)?;
            let mut lines = row.begin();
            lines.extend(row.finish(&stmt.code)?);
            skip.push(once(words, &lines.join("\n"))?);
            if row.save() {
                once(words, &stmt.checks.join("\n"))?;
            }
        }
        let p = prove(&tree, path, &skip)
            .ok_or_else(|| format!("Untracked use of cleanup effect {path}"))?;
        if p.line(path, width) != format!("{TAG}{proof}") {
            return Err(format!("Changed cleanup lifetime {path}"));
        }
        releases += p.releases.len();
    }
    if all.iter().filter(|&&s| s == END).count() != releases + 1 {
        return Err("Unreported effect release".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PATH: &str = "scene.pool[i0]";
    const BODY: &str = r#"
        void publish(int i) {
            UMSV47_libNtve_gf_CreateModelAtPoint("Orb",p);
            UMSV47_ActorSend(libNtve_gf_ActorLastCreated(),libNtve_gf_SetHeight(-10.0));
            scene.pool[scene.count]=libNtve_gf_ActorLastCreated();
        }
        void finish(int i) {UMSV47_ActorSend(scene.pool[i],"Destroy Immediate");}
    "#;
    fn lower_test(code: &str) -> Option<String> {
        let field = Field {
            kind: "actor".into(),
            path: PATH.into(),
            axes: vec![("i0".into(), "9".into())],
        };
        let mut module = "State scene;\n".to_string() + galaxy!("ActorOwners");
        let mut worker = format!("// Привет 🪐\n{code}");
        let all = lower(
            &[field],
            &["scene.pool[]".into()],
            &mut [&mut module, &mut worker],
        )
        .unwrap();
        let (kind, line) = all.get(PATH)?;
        assert_eq!(*kind, 2);
        let packed = format!("{module}\n{worker}");
        let words = tokens(&packed).unwrap();
        let tree = Tree::new(&words, true).unwrap();
        assert_eq!(&prove(&tree, PATH, &[]).unwrap().line(PATH, "9"), line);
        Some(worker)
    }
    #[test]
    fn release_is_exact_and_preserves_opaque_uses() {
        let code = lower_test(BODY).unwrap();
        assert!(code.contains("scene.pool[i]=UMSV58_End(scene.pool[i],"));
        for bad in [
            BODY.replace("pool[i]", "pool[Next()]"),
            BODY.replace("Destroy Immediate", "SetScale 2"),
            BODY.replace("UMSV47_ActorSend(scene", "ActorSend(scene"),
            BODY.replace(
                "scene.pool[scene.count]",
                "Wait(1,c_timeGame);scene.pool[scene.count]",
            ),
            BODY.replace(
                "scene.pool[scene.count]",
                "x=libNtve_gf_ActorLastCreated();scene.pool[scene.count]",
            ),
            BODY.replace(
                "void finish",
                "bool alive(){ return scene.pool[0]!=null; } void finish",
            ),
            BODY.replace("void finish", "void copy(){other=scene;} void finish"),
            BODY.replace(
                "void finish",
                "void use(){User(scene.pool[1]);} void finish",
            ),
        ] {
            assert!(lower_test(&bad).is_none(), "{bad}");
        }
        let tampered = code.replace("pool[i]=UMSV58", "pool[j]=UMSV58");
        let source = format!("State scene;{tampered}");
        let words = tokens(&source).unwrap();
        assert!(prove(&Tree::new(&words, true).unwrap(), PATH, &[]).is_none());
    }
}
