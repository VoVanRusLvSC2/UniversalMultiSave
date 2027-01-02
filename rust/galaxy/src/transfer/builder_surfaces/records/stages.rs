//! A record-backed window has a mandatory first image and a second
//! image created after the last park. A stopped or skipped continuation
//! leaves exactly the first image. No generation can run twice.
use super::{normalized, published_members, valid_recipe, Graph, HashSet, Index, Syntax, TARGETS};
use crate::keys::{binding_key, fingerprint};

/// Emission and the packed check must agree with the wait scheduler's limit.
pub fn runtime() -> String {
    galaxy!("StagedWindow53").replace("@capacity", &crate::frames::CAPACITY.to_string())
}

pub struct Stage {
    pub first: String,
    pub late: String,
    pub owner: usize,
    pub steps: usize,
    pub chain: String,
    pub worker: String,
    pub signature: String,
}

pub(crate) fn factories(a: &[&str], b: &[&str]) -> String {
    fingerprint(
        &a.iter()
            .chain(b)
            .map(|w| {
                w.strip_prefix("UMSX_")
                    .filter(|n| TARGETS.contains(n))
                    .unwrap_or(w)
            })
            .collect::<Vec<_>>()
            .join("\t"),
    )
}
impl Stage {
    pub fn note(&self, parent: &str) -> String {
        format!(
            "StagedWindow53\tDialog\t{parent}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.first, self.late, self.owner, self.steps, self.chain, self.worker, self.signature
        )
    }
    pub fn call(&self, parent: &str, phase: u8) -> String {
        let key = binding_key(parent, "Dialog");
        let a = binding_key(&self.first, "Control");
        let b = binding_key(&self.late, "Control");
        let fail = if phase == 1 {
            "return false;"
        } else {
            "return;"
        };
        format!(
            r#"if (!UMSF53_StagedWindow("{key}","{a}","{b}",{parent},{},{},{},{},{phase})) {{ {fail} }}"#,
            self.first, self.late, self.owner, self.steps
        )
    }
}

// Undo just the two checked allocation forms. The guard, error key and
// failure return must also be present in the factory shipped with the map.
fn recipe(body: &[&str], key: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        fn name(v: &str) -> &str {
            v.strip_prefix("UMSX_")
                .filter(|n| TARGETS.contains(n))
                .unwrap_or(v)
        }
        if body[i] == "if" {
            let op = name(body.get(i + 2)?);
            if body.get(i + 1) != Some(&"(")
                || !matches!(op, "DialogCreate" | "libNtve_gf_CreateDialogItemImage")
            {
                return None;
            }
            let end = i + 2 + body[i + 2..].iter().position(|&w| w == "<=")?;
            let msg = format!("\"Widget constructor failed {key} {op}\"");
            let guard = [
                "<=",
                "0",
                ")",
                "{",
                "DataTableSetString",
                "(",
                "true",
                ",",
                "\"UMS.VerifyError\"",
                ",",
                &msg,
                ")",
                ";",
                "return",
                ";",
                "}",
            ];
            if !body[end..].starts_with(&guard) {
                return None;
            }
            out.extend(body[i + 2..end].iter().copied());
            out.push(";");
            i = end + guard.len();
        } else {
            if matches!(
                name(body[i]),
                "DialogCreate" | "libNtve_gf_CreateDialogItemImage"
            ) {
                return None;
            }
            out.push(body[i]);
            i += 1;
        }
    }
    Some(out.join(" "))
}

// A resumed upstream worker must skip the arm that fires the next
// trigger. Bind its claim and parent to the same worker and forbid any
// additional PC write or park before that arm.
fn dispatch(w: &[&str], entry: &str, trigger: &str) -> bool {
    let Some(owner) = entry.strip_prefix("UMSW_Run") else {
        return false;
    };
    if owner.parse::<usize>().is_err() {
        return false;
    }
    let code = format!(
        "uwSlot=UMSW_Claim({owner});uwParent=UMSW_Parent({trigger},uwSlot);
        if(uwSlot>0){{uwPc=uwStep[uwSlot];uwDelay=uwDeadline[uwSlot];
        uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;
        if(!UMSW_Sleep(uwSlot,uwDelay)){{return true;}}}}else{{uwPc=0;}}"
    );
    let Some(words) = lex(&code) else {
        return false;
    };
    w.windows(words.len()).filter(|s| *s == words).count() == 1
        && w.windows(2)
            .filter(|s| s[0] == "uwPc" && matches!(s[1], "=" | "+=" | "-=" | "++" | "--"))
            .count()
            == 2
        && !w.contains(&"UMSW_Park")
}

fn lex(code: &str) -> Option<Vec<&str>> {
    crate::tokens(code)
        .map(|t| t.ok().map(|t| t.text))
        .collect()
}

fn park(w: &[&str], i: usize, owner: usize, step: usize, trigger: &str) -> Option<()> {
    let delay = w.get(i.checked_sub(4)?)?;
    let code = format!(
        "if(uwPc=={step}){{uwPc=0;}}else if(uwPc==0){{
        uwDelay={delay};uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});
        if(uwSlot>0){{uwParentId[uwSlot]=uwParent;}}if(uwSlot>0){{}}
        if(!UMSW_Sleep(uwSlot,uwDelay)){{return true;}}}}"
    );
    let pattern = lex(&code)?;
    let start = i.checked_sub(pattern.iter().position(|&s| s == "UMSW_Park")?)?;
    w[start..].starts_with(&pattern).then_some(())
}

const FRESH: &[&str] = &["if", "(", "uwPc", "==", "0", ")", "{"];

impl<'s> Index<'s> {
    fn top_level(&self, lo: usize, at: usize) -> bool {
        (lo + 1..at).all(|p| self.words[p] != "{" || self.tree.closes[p] < at)
    }

    // Follow only unaliased TriggerExecute edges in non-looping, fresh
    // arms. A fixed callback with no subscriptions alone is not single-use.
    fn startup(
        &self,
        mut entry: &'s str,
        report: &[String],
        graph: Option<&Graph>,
    ) -> Option<String> {
        let w = &self.words;
        let mut seen = HashSet::new();
        let mut path = Vec::new();
        let mut prefix = None;
        loop {
            if !seen.insert(entry)
                || !(entry.starts_with("UMSW_Run") || entry.starts_with("UMSX_Action"))
            {
                return None;
            }
            let refs = self.uses.get(entry)?;
            if refs.len() != 2 {
                return None;
            }
            let call = *refs
                .iter()
                .find(|&&i| w[i + 1..].starts_with(&["(", ")", ";"]))?;
            let (lo, _, callback) = self.owner(call)?;
            if !matches!(w[call - 1], ";" | "{" | "}")
                || !self.top_level(lo, call)
                || self.uses.get(callback)?.len() != 1
            {
                return None;
            }
            let quoted = format!("\"{callback}\"");
            let mut ids = w
                .windows(6)
                .filter(|r| r[1..] == ["=", "TriggerCreate", "(", &quoted, ")"]);
            let id = ids.next()?[0];
            if prefix
                .take()
                .is_some_and(|(lo, pos)| !dispatch(&w[lo..pos], entry, id))
                || ids.next().is_some()
                || graph.is_some_and(|g| {
                    g.triggers.get(id).is_none_or(|c| c != callback)
                        || [entry, id, callback].iter().any(|&v| g.imports.contains(v))
                })
            {
                return None;
            }
            let mut root = 0;
            let mut next = None;
            for &i in self.uses.get(id)? {
                let left = &w[..i];
                let right = &w[i + 1..];
                if left.ends_with(&["TriggerExecute", "("])
                    && right.starts_with(&[",", "true", ",", "false", ")", ";"])
                {
                    let pos = i - 2;
                    let (l, _, src) = self.owner(pos)?;
                    if next.replace(src).is_some() {
                        return None;
                    }
                    if src.starts_with("UMSW_Run") {
                        let start = pos.checked_sub(FRESH.len())?;
                        if start <= l
                            || !matches!(w[start - 1], ";" | "{" | "}")
                            || &w[start..pos] != FRESH
                            || !self.top_level(l, start)
                        {
                            return None;
                        }
                        prefix = Some((l, start));
                    } else if !self.top_level(l, pos) || !matches!(w[pos - 1], ";" | "{" | "}") {
                        return None;
                    }
                } else if left.ends_with(&["TriggerAddEventMapInit", "("])
                    && right.starts_with(&[")", ";"])
                {
                    root += 1;
                } else if !(left.ends_with(&["trigger"])
                    || right.starts_with(&["=", "TriggerCreate", "(", &quoted, ")", ";"])
                    || (left.ends_with(&["]", "="])
                        && i >= 5
                        && w[i - 5] == "uwMap"
                        && right.starts_with(&[";", "uwLimit"]))
                    || (i >= 2
                        && w[i - 1] == "("
                        && matches!(
                            w[i - 2],
                            "UMSW_Parent"
                                | "TriggerEnable"
                                | "UMSX_TriggerStop"
                                | "TriggerStop"
                                | "TriggerActiveCount"
                                | "TriggerGetFunction"
                        ))
                    || (i >= 8
                        && w[i - 8..i - 6] == ["UMSW_Park", "("]
                        && left.ends_with(&["uwDelay", ","]))
                    || (graph.is_none()
                        && (left.ends_with(&["UMS_RegisterTrigger", "(", "k", ","])
                            || matches!(right, ["==" | "!=", "null", ..]))))
                {
                    return None;
                }
            }
            let event = match (root, next) {
                (1, None) => "TriggerAddEventMapInit",
                (0, Some(_)) => "no subscriptions",
                _ => return None,
            };
            let prefix =
                format!("Supported\ttrigger\t{id}\tSingle startup binding {callback}, {event}.");
            if report.iter().filter(|s| s.starts_with(&prefix)).count() != 1 {
                return None;
            }
            path.push(id);
            if let Some(src) = next {
                entry = src
            } else {
                return Some(path.join(","));
            }
        }
    }

    fn exclusive(
        &self,
        factories: &[String],
        field: &str,
        parent: &str,
        head: std::ops::Range<usize>,
        suffix: std::ops::Range<usize>,
        graph: Option<&Graph>,
    ) -> Option<()> {
        let w = &self.words;
        let window = field == parent;
        let invalid = if window {
            "c_invalidDialogId"
        } else {
            "c_invalidDialogControlId"
        };
        let mut resets = 0;
        for (i, end) in self.references(field)? {
            if head.contains(&i) || suffix.contains(&i) {
                continue;
            }
            let (_, _, f) = self.owner(i)?;
            if f == "InitGlobals" && w[end..].starts_with(&["=", invalid, ";"]) {
                resets += 1;
                continue;
            }
            if graph.is_none()
                && (matches!(
                    f,
                    "UMS_AutoRefresh"
                        | "UMS_AutoSave"
                        | "UMS_AutoCheckFields"
                        | "UMS_AutoPrepareFields"
                        | "UMSX_Prepare"
                        | "UMS_AutoRestore"
                ) || factories.iter().any(|name| name == f))
            {
                continue;
            }
            let op = w[i.checked_sub(2)?];
            if w[i - 1] != "("
                || !matches!(w.get(end)?, &"," | &")")
                || graph.is_some_and(|g| g.imports.contains(op))
                || !(if window {
                    matches!(op, "DialogGetTransparency" | "UMSL47_HideDialog")
                } else {
                    matches!(op, "UMSX_Fade" | "libNtve_gf_SetDialogItemBlendMode")
                })
            {
                return None;
            }
        }
        (resets == 1).then_some(())
    }

    pub fn staged(
        &self,
        parent: &str,
        head: &[&str],
        tail: &[&str],
        graph: Option<&Graph>,
        report: &[String],
    ) -> Option<Stage> {
        let [first]: [String; 1] = published_members(head)?.try_into().ok()?;
        let [late]: [String; 1] = published_members(tail)?.try_into().ok()?;
        if parent == first
            || parent == late
            || first == late
            || [parent, &first, &late].iter().any(|id| {
                !id.contains('.')
                    || id.contains('[')
                    || graph.is_some_and(|g| {
                        g.imports.contains(*id) || g.imports.contains(id.split('.').next().unwrap())
                    })
            })
        {
            return None;
        }
        if let Some(g) = graph {
            if self.words.contains(&"DialogDestroyAll") {
                return None;
            }
            for links in [&g.controls, &g.children] {
                if links.values().filter(|v| *v == parent).count() != 2
                    || [&first, &late]
                        .iter()
                        .any(|&v| links.get(v).is_none_or(|p| p != parent))
                {
                    return None;
                }
            }
        }
        let rows = report
            .iter()
            .filter_map(|s| s.strip_prefix("BuilderControl49\tControl\t"))
            .filter(|s| s.split('\t').nth(1) == Some(parent))
            .collect::<Vec<_>>();
        if rows.len() != 2
            || [&first, &late].iter().any(|id| {
                report
                    .iter()
                    .filter(|s| s.starts_with(&format!("Supported\tControl\t{id}\t")))
                    .count()
                    != 1
                    || !rows.iter().any(|r| {
                        r.starts_with(&format!(
                            "{id}\t{parent}\tc_triggerControlTypeImage\tChild\t"
                        ))
                    })
                    || !report.contains(&format!("ChildPresence48\tControl\t{id}\t{parent}"))
            })
        {
            return None;
        }
        let a = recipe(head, &binding_key(parent, "Dialog"))?;
        let b = recipe(tail, &binding_key(&late, "Control"))?;
        let code = format!("{a} {b}");
        let syntax = Syntax::parse(&code).ok()?;
        let words = normalized(&syntax);
        let empty = Graph::default();
        if valid_recipe(
            &syntax,
            &words,
            parent,
            &[first.clone(), late.clone()],
            graph.unwrap_or(&empty),
            None,
            false,
        )? != 0
        {
            return None;
        }
        let cut = Syntax::parse(&a).ok()?.items.len();
        let (first_body, last_body) = words.split_at(cut);
        let image = "libNtve_gf_CreateDialogItemImage";
        if last_body.first() != Some(&image) || !first_body.contains(&image) {
            return None;
        }
        let w = &self.words;
        let mut sites = self.references(parent)?.into_iter().filter(|&(i, end)| {
            w[end..].starts_with(&["=", "DialogLastCreated", "(", ")", ";"])
                && self.owner(i).is_some_and(|r| r.2.starts_with("UMSW_Run"))
        });
        let at = sites.next()?.0;
        if sites.next().is_some() {
            return None;
        }
        let (lo, hi, entry) = self.owner(at)?;
        let owner = entry.strip_prefix("UMSW_Run")?.parse::<usize>().ok()?;
        let from = lo + w[lo..at].iter().rposition(|&s| s == "DialogCreate")?;
        let to = from + cut;
        if owner == 0
            || owner > 1024
            || !w[..from].ends_with(FRESH)
            || from <= lo + FRESH.len()
            || !matches!(w[from - FRESH.len() - 1], ";" | "{" | "}")
            || !self.top_level(lo, from - 1)
            || w.get(from..to)? != first_body
            || w.get(to) != Some(&"}")
        {
            return None;
        }
        let start = to + w[to..hi].iter().position(|&t| t == image)?;
        let end = start + last_body.len();
        if end > hi || !w[..start].ends_with(FRESH) || &w[start..end] != last_body {
            return None;
        }
        let chain = self.startup(entry, report, graph)?;
        let trigger = chain.split(',').next()?;
        let mut steps = 0;
        for i in lo..hi {
            if (from..to).contains(&i) || (start..end).contains(&i) {
                continue;
            }
            match w[i] {
                "UMSW_Park" if i > to && i < start => {
                    steps += 1;
                    if self.tree.items.get(i.checked_sub(4)?)?.kind != crate::Kind::Number {
                        return None;
                    }
                    park(w, i, owner, steps, trigger)?;
                }
                "UMSW_Park"
                | "Wait"
                | "while"
                | "for"
                | "do"
                | "DialogCreate"
                | "DialogLastCreated"
                | "DialogControlLastCreated"
                | "DialogControlCreate"
                | "DialogControlHookupStandard" => return None,
                name if name.starts_with("libNtve_gf_CreateDialogItem") => return None,
                _ => {}
            }
        }
        let owner_id = owner.to_string();
        let count = steps.to_string();
        let map = [
            "uwMap", "[", &owner_id, "]", "=", trigger, ";", "uwLimit", "[", &owner_id, "]", "=",
            &count, ";",
        ];
        if steps == 0
            || w.windows(5)
                .filter(|s| {
                    s[1..] == ["[", &owner_id, "]", "="] && matches!(s[0], "uwMap" | "uwLimit")
                })
                .count()
                != 2
            || w.windows(map.len()).filter(|r| *r == map).count() != 1
            || !dispatch(&w[lo..from - 1], entry, trigger)
            || w[lo..hi].iter().filter(|&&s| s == "UMSW_Sleep").count() != steps + 1
            || w[lo..hi]
                .windows(2)
                .filter(|s| s[0] == "uwPc" && matches!(s[1], "=" | "+=" | "-=" | "++" | "--"))
                .count()
                != steps + 2
        {
            return None;
        }
        let key = binding_key(parent, "Dialog");
        let generated = [
            format!("UMSX_UI{key}"),
            format!("UMSX_Retire{key}"),
            format!("UMSX_Child{}", binding_key(&first, "Control")),
            format!("UMSX_Child{}", binding_key(&late, "Control")),
        ];
        for field in [parent, &first, &late] {
            self.exclusive(&generated, field, parent, from..to, start..end, graph)?;
        }
        Some(Stage {
            first,
            late,
            owner,
            steps,
            chain,
            signature: factories(head, tail),
            worker: fingerprint(
                &self.tree.items[lo..hi]
                    .iter()
                    .map(|t| t.text)
                    .collect::<Vec<_>>()
                    .join("\t"),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DIALOG: &str = "DialogCreate(32,32,c_anchorTop,0,0,true)";
    const FIRST:&str="libNtve_gf_CreateDialogItemImage(panel.win,32,32,c_anchorTop,0,0,StringToText(\"\"),\"first\",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal)";
    const LAST:&str="libNtve_gf_CreateDialogItemImage(panel.win,32,32,c_anchorTop,0,0,StringToText(\"\"),\"last\",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal)";

    fn source() -> String {
        format!(
            r#"
        State panel;
        trigger start;
        trigger show;
        void InitGlobals(){{panel.win=c_invalidDialogId;panel.a=c_invalidDialogControlId;panel.b=c_invalidDialogControlId;}}
        void Init(){{start=TriggerCreate("Begin");TriggerAddEventMapInit(start);show=TriggerCreate("Show");uwMap[3]=show;uwLimit[3]=1;}}
        bool Begin(){{UMSX_Action8();return true;}}
        bool UMSX_Action8(){{TriggerExecute(show,true,false);return true;}}
        bool Show(){{UMSW_Run3();return true;}}
        bool UMSW_Run3(){{
          uwSlot=UMSW_Claim(3);uwParent=UMSW_Parent(show,uwSlot);
          if(uwSlot>0){{uwPc=uwStep[uwSlot];uwDelay=uwDeadline[uwSlot];uwDeadline[uwSlot]=GameGetMissionTime()+uwDelay;
          if(!UMSW_Sleep(uwSlot,uwDelay)){{return true;}}}}else{{uwPc=0;}}
          if(uwPc==0){{{DIALOG};panel.win=DialogLastCreated();{FIRST};panel.a=DialogControlLastCreated();}}
          if(uwPc==1){{uwPc=0;}}else if(uwPc==0){{
            uwDelay=1.5;uwSlot=UMSW_Park(3,1,uwDelay,show);
            if(uwSlot>0){{uwParentId[uwSlot]=uwParent;}}if(uwSlot>0){{}}
            if(!UMSW_Sleep(uwSlot,uwDelay)){{return true;}}}}
          if(uwPc==0){{{LAST};panel.b=DialogControlLastCreated();}}
          return true;
        }}"#
        )
    }

    fn accepts(src: &str, last: &str, missing: bool) -> bool {
        let mut graph = Graph::default();
        let mut rows = vec![];
        for (t, f, event) in [
            ("start", "Begin", "TriggerAddEventMapInit"),
            ("show", "Show", "no subscriptions"),
        ] {
            graph.triggers.insert(t.into(), f.into());
            rows.push(format!(
                "Supported\ttrigger\t{t}\tSingle startup binding {f}, {event}."
            ));
        }
        for id in ["panel.a", "panel.b"] {
            graph.controls.insert(id.into(), "panel.win".into());
            graph.children.insert(id.into(), "panel.win".into());
            rows.push(format!(
                "BuilderControl49\tControl\t{id}\tpanel.win\tc_triggerControlTypeImage\tChild\t"
            ));
            rows.push(format!("ChildPresence48\tControl\t{id}\tpanel.win"));
            rows.push(format!("Supported\tControl\t{id}\tBuilder stock control."));
        }
        if missing {
            rows.pop();
        }
        let guard = |key: &str, action: &str| {
            let op = action.split_once('(').unwrap().0;
            format!(
                r#"if({action}<=0){{DataTableSetString(true,"UMS.VerifyError","Widget constructor failed {key} {op}");return;}}"#
            )
        };
        let key = binding_key("panel.win", "Dialog");
        let a = format!(
            "{}panel.win=DialogLastCreated();{}panel.a=DialogControlLastCreated();",
            guard(&key, DIALOG),
            guard(&key, FIRST)
        );
        let b = format!(
            "{}panel.b=DialogControlLastCreated();",
            guard(&binding_key("panel.b", "Control"), last)
        );
        Index::parse(src)
            .unwrap()
            .staged(
                "panel.win",
                &lex(&a).unwrap(),
                &lex(&b).unwrap(),
                Some(&graph),
                &rows,
            )
            .is_some()
    }

    #[test]
    fn constructor_and_every_child_must_match() {
        let src = source();
        assert!(accepts(&src, LAST, false));
        assert!(!accepts(&src, FIRST, false));
        assert!(!accepts(&src, LAST, true));
        let changed = LAST.replace("32,32", "size,32");
        assert!(!accepts(&src.replace(LAST, &changed), &changed, false));
    }
    #[test]
    fn reject_reentry_damaged_frames_and_leaked_ownership() {
        let src = source();
        for (old, new) in [
            (
                "TriggerExecute(show,true,false);",
                "TriggerExecute(show,true,false);TriggerExecute(show,true,false);",
            ),
            (
                "TriggerExecute(show,true,false);",
                "while(active){TriggerExecute(show,true,false);}",
            ),
            (
                "TriggerExecute(show,true,false);",
                "other=show;TriggerExecute(show,true,false);",
            ),
            ("UMSW_Claim(3)", "UMSW_Claim(2)"),
            ("uwPc=uwStep[uwSlot]", "uwPc=0"),
            ("UMSW_Park(3,1", "UMSW_Park(3,2"),
            ("uwLimit[3]=1", "uwLimit[3]=2"),
            ("uwParentId[uwSlot]=uwParent;", ""),
            (
                "panel.b=DialogControlLastCreated();",
                "panel.b=DialogControlLastCreated();panel.b=peer;",
            ),
            (
                "panel.b=DialogControlLastCreated();",
                "panel.b=DialogControlLastCreated();x=DialogControlLastCreated();",
            ),
            (
                "panel.b=DialogControlLastCreated();",
                "panel.b=DialogControlLastCreated();DialogDestroy(panel.win);",
            ),
        ] {
            assert!(src.contains(old));
            assert!(!accepts(&src.replace(old, new), LAST, false), "{new}");
        }
    }
}
