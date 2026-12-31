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

// A unit owner may be used as an index only on the explicit-clear path.
// There we retain the original expressions and their evaluation count.
fn tracked_index(w: Words) -> bool {
    index(w) || matches!(w, ["UnitGetOwner", "(", unit, ")"] if ident(unit))
}

fn static_transform(message: &str) -> bool {
    let Some(command) = message.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return false;
    };
    let Some((op, values)) = command.split_once(' ') else {
        return false;
    };
    match op {
        "SetTintColor" => {
            let mut rgb = values.split(',');
            (0..3).all(|_| rgb.next().is_some_and(|s| s.parse::<u8>().is_ok()))
                && rgb.next().is_none()
        }
        "SetScale" => values
            .parse::<f64>()
            .is_ok_and(|v| v.is_finite() && v > 0.0),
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
            "UMSV47_libNtve_gf_PlayAnimation" => {
                let [LAST, "(", ")", ",", "c_animNameDefault", ",", props, ",", "c_animFlagPlayForever", ",", "c_animTimeDefault"] =
                    args
                else {
                    return None;
                };
                if !props.starts_with('"') || props.len() < 3 {
                    return None;
                }
                pos = open - 1;
            }
            SEND => {
                if let [LAST, "(", ")", ",", message] = args {
                    if !static_transform(message) {
                        return None;
                    }
                    pos = open - 1;
                    continue;
                }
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
                if let [host, ",", link, ",", socket] = args {
                    if ident(host)
                        && [link, socket]
                            .iter()
                            .all(|v| v.starts_with('"') && v.len() > 2)
                    {
                        match name {
                            "UMSV47_libNtve_gf_AttachActorToUnit" => return Some(4),
                            "UMSV47_libNtve_gf_AttachModelToUnit" => return Some(5),
                            _ => {}
                        }
                    }
                }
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
    explicit: usize,
    // Token index of each callee and the side-effect-free lvalue to clear.
    releases: Vec<(usize, String)>,
}
impl Proof {
    fn line(&self, path: &str, width: &str) -> String {
        format!(
            "{TAG}{path}\t{width}\t{}\t{}\t{}",
            self.kind,
            self.writes,
            self.releases.len() + self.explicit
        )
    }
}

fn prove(tree: &Tree, path: &str, skip: &[Range<usize>]) -> Option<Proof> {
    let w = tree.w;
    let mut uses = tree.uses(path, "actor", skip, tracked_index)?.into_iter();
    let mut kind = None;
    let mut writes = 0;
    let mut releases = vec![];
    let mut explicit = 0;
    let mut needs_clear = false;
    while let Some((i, end)) = uses.next() {
        if w[i - 1] == "(" && matches!(w.get(end..end + 3), Some(["==" | "!=", "null", ")"])) {
            needs_clear = true;
            continue;
        }
        if w.get(end..end + 5) == Some(&["=", LAST, "(", ")", ";"]) {
            let k = factory(tree, i)?;
            if kind.replace(k).is_some_and(|prior| prior != k) {
                return None;
            }
            writes += 1;
            continue;
        }
        let direct = i >= 3 && matches!(w[i - 3], "{" | "}" | ";") && w[i - 2..i] == [SEND, "("];
        let (call, after) = if tree.packed && !direct {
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
            if !direct {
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
        // Never introduce an earlier clear if the map observes nullness.
        // Consume an existing clear only for the identical, adjacent lvalue.
        if direct {
            let next = close + 2;
            let eq = next + end - i;
            if w.get(next..eq) == Some(&w[i..end]) && w.get(eq..eq + 3) == Some(&["=", "null", ";"])
            {
                if uses.next()? != (next, eq) {
                    return None;
                }
                explicit += 1;
                continue;
            }
            if tree.packed {
                return None;
            }
        }
        if w[i..end].contains(&"(") {
            return None;
        }
        releases.push((call, w[i..end].concat()));
    }
    if (releases.is_empty() && explicit == 0) || (needs_clear && !releases.is_empty()) {
        return None;
    }
    if matches!(kind, Some(4 | 5)) && !releases.is_empty() {
        return None;
    }
    Some(Proof {
        kind: kind?,
        writes,
        explicit,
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
        if !matches!(k, 1 | 2 | 4 | 5)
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
        assert_eq!(
            *kind,
            if code.contains("AttachModelToUnit") {
                5
            } else {
                2
            }
        );
        let packed = format!("{module}\n{worker}");
        let words = tokens(&packed).unwrap();
        let tree = Tree::new(&words, true).unwrap();
        assert_eq!(&prove(&tree, PATH, &[]).unwrap().line(PATH, "9"), line);
        Some(worker)
    }
    #[test]
    fn guarded_destruction_preserves_explicit_clear_and_checks_every_use() {
        let template = r#"
          void publish(int i) {
            UMSV47_libNtve_gf_CreateModelAtPoint("Orb",p);
            UMSV47_ActorSend(libNtve_gf_ActorLastCreated(),"SetTintColor 255,255,0");
            scene.pool[scene.count]=libNtve_gf_ActorLastCreated();
          }
          void finish(int i) {
            if ((scene.pool[i]!=null)) {
                UMSV47_ActorSend(scene.pool[i],"Destroy Immediate");
                scene.pool[i]=null;
            }
          }"#;
        assert!(lower_test(template).unwrap().ends_with(template));
        let attached = template.replace("CreateModelAtPoint(\"Orb\",p)", "AttachModelToUnit(u,\"Glow\",\"Origin\")")
            .replace("SetTintColor 255,255,0","SetScale 0.3")
            .replace("scene.pool[scene.count]", "UMSV47_libNtve_gf_PlayAnimation(libNtve_gf_ActorLastCreated(),c_animNameDefault,\"Stand\",c_animFlagPlayForever,c_animTimeDefault);scene.pool[UnitGetOwner(u)]")
            .replace("pool[i]", "pool[UnitGetOwner(u)]");
        assert!(lower_test(&attached).unwrap().ends_with(&attached));
        for bad in [
            template.replace("pool[i]=null", "pool[j]=null"),
            template.replace("scene.pool[i]=null;", ""),
            template.replace(
                "scene.pool[i]=null",
                "Wait(1,c_timeGame);scene.pool[i]=null",
            ),
            template.replace("255,255,0", "256,0,1"),
            template.replace("!=null", "==other"),
            attached.replace("c_animFlagPlayForever", "c_animFlagNonLooping"),
            attached.replace("UnitGetOwner", "NextIndex"),
            attached.replace("AttachModelToUnit(u,", "AttachModelToUnit(Choose(),"),
        ] {
            assert!(lower_test(&bad).is_none(), "{bad}");
        }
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
