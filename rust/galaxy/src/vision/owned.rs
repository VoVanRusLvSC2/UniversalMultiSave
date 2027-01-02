//! Closed, invocation-owned vision references. A region can alternate between
//! a placed handle, an entire map and runtime geometry. The slot journal knows
//! the actual recipe, but only a paired constructor can establish ownership.
use super::{
    codec::{capacity, Rule},
    proofs::{dimensions, Proof},
};
use crate::{calls::Syntax, inventory::policy::Field, Kind};
use std::collections::{BTreeMap, HashMap};
mod copied;

#[derive(Default, Debug, PartialEq)]
struct Trace {
    creates: usize,
    destroys: usize,
    guards: usize,
    enables: BTreeMap<(String, bool), usize>,
}

struct Index<'a> {
    tree: Syntax<'a>,
    creators: HashMap<usize, usize>,
}

impl<'a> Index<'a> {
    fn new(source: &'a str) -> Option<Self> {
        let tree = Syntax::parse(source).ok()?;
        let creators = tree
            .calls("VisRevealerCreate")
            .filter(|c| c.name == "VisRevealerCreate" && c.spans.len() == 2)
            .map(|c| (c.after + 1, c.index))
            .collect();
        Some(Self { tree, creators })
    }
    fn at(&self, index: usize) -> &str {
        self.tree.items.get(index).map_or("", |t| t.text)
    }

    // Resolve the member before evaluating restrictions on its indices.
    // players[EventPlayer()].score is unrelated to players[i].sight. An
    // escape of the whole record, however, still invalidates the proof.
    fn sibling(&self, start: usize, pattern: &Syntax<'_>) -> bool {
        let mut j = start;
        let mut i = 0;
        while i < pattern.items.len() {
            match pattern.items[i].text {
                "[" if self.at(j) == "[" => {
                    j = self.tree.closes[j] + 1;
                    i = pattern.closes[i] + 1;
                }
                "." if self.at(j) == "." => {
                    let Some(member) = self.tree.items.get(j + 1) else {
                        return false;
                    };
                    if member.kind != Kind::Name {
                        return false;
                    }
                    if pattern
                        .items
                        .get(i + 1)
                        .is_some_and(|p| p.text != member.text)
                    {
                        return true;
                    }
                    i += 2;
                    j += 2;
                }
                expected if self.at(j) == expected => {
                    i += 1;
                    j += 1;
                }
                _ => return false,
            }
        }
        false
    }

    fn matches(&self, at: usize, words: &[&str]) -> bool {
        words
            .iter()
            .enumerate()
            .all(|(offset, word)| self.at(at + offset) == *word)
    }

    // Lowered workers wrap a null guard in a PC check, then wrap its
    // straight-line body again. Accept only that exact generated shape.
    fn retirement(&self, start: usize, end: usize, lowered: bool) -> bool {
        let mut left = start;
        while left > 0 && self.at(left - 1) == "(" {
            left -= 1;
        }
        if left == start {
            return false;
        }
        let direct = left > 0 && self.at(left - 1) == "if";
        let prefix = ["if", "(", "false", "||", "(", "uwPc", "==", "0", "&&"];
        let wrapped = !direct
            && lowered
            && left >= prefix.len()
            && self.matches(left - prefix.len(), &prefix);
        if !direct && !wrapped {
            return false;
        }
        let open = if direct {
            left
        } else {
            left - prefix.len() + 1
        };
        let close = self.tree.closes[open];
        if close < end + 2
            || !(end + 2..=close).all(|n| self.at(n) == ")")
            || self.at(close + 1) != "{"
        {
            return false;
        }
        let mut body = close + 2;
        if wrapped {
            let inner = ["if", "(", "uwPc", "==", "0", ")", "{"];
            if !self.matches(body, &inner) {
                return false;
            }
            body += inner.len();
        }
        if !self.matches(body, &["VisRevealerDestroy", "("]) {
            return false;
        }
        body += 2;
        for i in start..end {
            if self.at(body) != self.at(i) {
                return false;
            }
            body += 1;
        }
        if !self.matches(body, &[")", ";", "}"]) {
            return false;
        }
        body += 3;
        if wrapped {
            if self.at(body) != "}" {
                return false;
            }
            body += 1;
        }
        self.at(body) != "else"
    }

    // The global container is an ordinary declaration, not an escape of
    // its fields. Require the exact record type, member and array width.
    fn record_declaration(&self, start: usize, field: &Field) -> bool {
        let Some((_, member)) = field.path.split_once('.') else {
            return false;
        };
        let Some(name) = member.strip_suffix("[i0]") else {
            return false;
        };
        let [(axis, width)] = field.axes.as_slice() else {
            return false;
        };
        if start < 1
            || axis != "i0"
            || self.at(start + 1) != ";"
            || self.tree.items[start - 1].kind != Kind::Name
            || (start > 1 && !matches!(self.at(start - 2), ";" | "}"))
        {
            return false;
        }
        let mut depth = 0usize;
        let mut found = false;
        for i in 0..start {
            if depth == 0 && self.matches(i, &["struct", self.at(start - 1), "{"]) {
                if found {
                    return false;
                }
                let end = self.tree.closes[i + 2];
                if !(i + 3..end).any(|j| self.matches(j, &["revealer", "[", width, "]", name, ";"]))
                {
                    return false;
                }
                found = true;
            }
            match self.at(i) {
                "{" => depth += 1,
                "}" => {
                    let Some(next) = depth.checked_sub(1) else {
                        return false;
                    };
                    depth = next;
                }
                _ => {}
            }
        }
        found && depth == 0
    }

    fn trace(&self, field: &Field, lowered: bool) -> Option<Trace> {
        let pattern = Syntax::parse(&field.path).ok()?;
        let root = pattern.items.first()?.text;
        let mut result = Trace::default();
        let mut record_declared = false;
        for (start, t) in self
            .tree
            .items
            .iter()
            .enumerate()
            .filter(|(_, t)| t.text == root)
        {
            if self.sibling(start, &pattern) {
                continue;
            }
            if self.at(start + 1) == ";" && self.record_declaration(start, field) {
                if record_declared {
                    return None;
                }
                record_declared = true;
                continue;
            }
            let mut j = start;
            let mut hit = true;
            let mut slot = None;
            let enable = start >= 2 && self.matches(start - 2, &["VisRevealerEnable", "("]);
            for (p, expected) in pattern.items.iter().enumerate() {
                if p > 0 && pattern.items[p - 1].text == "[" {
                    if enable && field.axes.len() == 1 {
                        if self.matches(j, &["UnitGetOwner", "(", "EventUnit", "(", ")", ")", "]"])
                        {
                            slot = Some("UnitGetOwner(EventUnit())");
                            j += 6;
                            continue;
                        }
                        if lowered
                            && self.matches(j, &["UnitGetOwner", "(", "uwEventUnit", ")", "]"])
                        {
                            slot = Some("UnitGetOwner(EventUnit())");
                            j += 4;
                            continue;
                        }
                        slot = Some(self.at(j));
                    }
                    if !matches!(self.tree.items.get(j)?.kind, Kind::Name | Kind::Number) {
                        return None;
                    }
                } else if self.at(j) != expected.text {
                    if p == 1
                        && self.at(j) == ";"
                        && start > 0
                        && (self.at(start - 1) == "]" || self.at(start - 1) == "revealer")
                    {
                        hit = false;
                        break;
                    }
                    return None;
                }
                j += 1;
            }
            if !hit {
                continue;
            }
            if start < 2 || self.at(start - 1) == "." || t.kind != Kind::Name {
                return None;
            }
            match self.at(j) {
                "," if enable
                    && self.matches(j + 2, &[")", ";"])
                    && start >= 3
                    && matches!(self.at(start - 3), "{" | ";" | "}") =>
                {
                    let active = match self.at(j + 1) {
                        "true" => true,
                        "false" => false,
                        _ => return None,
                    };
                    *result.enables.entry((slot?.into(), active)).or_default() += 1;
                }
                "=" if self.at(j + 1) == "VisRevealerLastCreated"
                    && self.at(j + 2) == "("
                    && self.at(j + 3) == ")"
                    && self.at(j + 4) == ";"
                    && self.at(start - 1) == ";" =>
                {
                    let &ctor = self.creators.get(&start)?;
                    if ctor == 0 || !matches!(self.at(ctor - 1), "{" | ";" | "}") {
                        return None;
                    }
                    result.creates += 1;
                }
                ")" if self.at(start - 2) == "VisRevealerDestroy"
                    && self.at(start - 1) == "("
                    && self.at(j + 1) == ";" =>
                {
                    result.destroys += 1
                }
                "!=" if self.at(j + 1) == "null" => {
                    if !self.retirement(start, j, lowered) {
                        return None;
                    }
                    result.guards += 1;
                }
                _ => return None,
            }
        }
        Some(result)
    }
}

/// Require the same direct uses before and after worker extraction. An
/// unrecognized writer leaves the original partial codec in place.
pub fn discover(original: &str, lowered: &[&str], fields: &[Field], known: &[Proof]) -> Vec<Proof> {
    discover_with_entries(original, lowered, fields, known, &[])
}

pub fn discover_with_entries(
    original: &str,
    lowered: &[&str],
    fields: &[Field],
    known: &[Proof],
    entries: &[(usize, String)],
) -> Vec<Proof> {
    let candidates = fields
        .iter()
        .filter(|f| {
            f.kind == "revealer"
                && !f.axes.is_empty()
                && !known.iter().any(|(path, _, _)| path == &f.path)
                && dimensions(f)
                    .and_then(|a| capacity(&a))
                    .is_some_and(|n| n <= 256)
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() || !original.contains("VisRevealerLastCreated") {
        return vec![];
    }
    let Some(before) = Index::new(original) else {
        return vec![];
    };
    let mut traces = BTreeMap::new();
    for field in &candidates {
        if let Some(trace) = before.trace(field, false).filter(|r| r.creates > 0) {
            let copies = copied::origins(&before, field, entries);
            traces.insert(field.path.clone(), (trace, copies));
        }
    }
    drop(before);
    if traces.is_empty() {
        return vec![];
    }
    let script = lowered.join("\n");
    let Some(after) = Index::new(&script) else {
        return vec![];
    };
    candidates
        .into_iter()
        .filter_map(|field| {
            let (old, copies) = traces.get(&field.path)?;
            let new = after.trace(field, true)?;
            if new == *old || copied::matches(&after, field, old, &new, copies) {
                Some((field.path.clone(), new.creates, Rule::Owned))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fields() -> Vec<Field> {
        vec![Field {
            path: "lights[i0]".into(),
            kind: "revealer".into(),
            axes: vec![("i0".into(), "8".into())],
        }]
    }
    #[test]
    fn tracked_enable_preserves_the_selector_and_boolean_across_workers() {
        let field = Field {
            path: "gv_view.lights[i0]".into(),
            ..fields().remove(0)
        };
        let source="struct View {revealer[8] lights; int other;}; View gv_view;
          void Open(){VisRevealerCreate(p,RegionEntireMap());gv_view.lights[p]=VisRevealerLastCreated();
          VisRevealerEnable(gv_view.lights[p],false);
          VisRevealerEnable(gv_view.lights[UnitGetOwner(EventUnit())],true);}";
        let body = source.split_once("void Open").unwrap().1;
        let worker = format!("void Open{}", body.replace("EventUnit()", "uwEventUnit"));
        let prove = |a: &str, b: &str| discover(a, &[b], std::slice::from_ref(&field), &[]);
        assert_eq!(prove(source, &worker).len(), 1);
        for bad in [
            worker.replace("false", "true"),
            worker.replace("uwEventUnit", "other"),
            worker.replace("lights[p],", "lights[q],"),
            worker.replace("Enable", "Publish"),
            worker.replace("false", "Next()"),
            format!("{worker} void Leak(){{Pass(gv_view);}}"),
        ] {
            assert!(prove(source, &bad).is_empty());
        }
        for bad in [
            source.replace("[8]", "[7]"),
            source.replace("View gv_view;", "View gv_view; View gv_view;"),
            source.replace("EventUnit()", "Pick()"),
            format!("{source} void Leak(){{View gv_view;}}"),
        ] {
            assert!(prove(&bad, &worker).is_empty());
        }
    }

    #[test]
    fn unrelated_record_indices_are_not_borrowed_handles() {
        let field = Field {
            path: "players[i0].lights[i1]".into(),
            kind: "revealer".into(),
            axes: vec![("i0".into(), "3".into()), ("i1".into(), "5".into())],
        };
        let src = "void Show(){VisRevealerCreate(p,area);players[p].lights[j]=VisRevealerLastCreated();Read(players[EventPlayer()].hero);}";
        let trace = |s: &str| Index::new(s).unwrap().trace(&field, false);
        assert_eq!(trace(src).unwrap().creates, 1);
        for unknown in [
            "players[EventPlayer()]",
            "players[EventPlayer()].lights[j]",
            "players[p].lights",
        ] {
            assert!(trace(&src.replace("players[EventPlayer()].hero", unknown)).is_none());
        }
    }

    #[test]
    fn pc_guard_is_only_allowed_on_a_lowered_isolated_retirement() {
        let new=SCRIPT.replace("if((lights[q]!=null)){VisRevealerDestroy(lights[q]);}",
            "if(false || (uwPc==0 && ((lights[q]!=null)))){if(uwPc==0){VisRevealerDestroy(lights[q]);}}");
        assert_eq!(discover(SCRIPT, &[&new], &fields(), &[]).len(), 1);
        assert!(discover(&new, &[&new], &fields(), &[]).is_empty());
        for corrupt in [
            new.replace("false", "true"),
            new.replace("if(uwPc==0)", "if(uwPc==1)"),
            new.replace("]);}", "]);Reward();}"),
            new.replace("]);}", "]);}else{Reward();}"),
        ] {
            assert!(discover(SCRIPT, &[&corrupt], &fields(), &[]).is_empty());
        }
    }

    const SCRIPT:&str="revealer[8] lights; void Open(){VisRevealerCreate(p,area);lights[p]=VisRevealerLastCreated();if((lights[q]!=null)){VisRevealerDestroy(lights[q]);}}";
    #[test]
    fn only_a_closed_lifecycle_with_the_same_uses_can_claim_the_journal() {
        let sites = |a: &str, b: &str| discover(a, &[b], &fields(), &[]);
        assert_eq!(
            sites(SCRIPT, SCRIPT),
            vec![("lights[i0]".into(), 1, Rule::Owned)]
        );
        for source in [
            SCRIPT.replace("lights[p]", "Yield();lights[p]"),
            SCRIPT.replace("lights[p]", "lights[Next()]"),
            SCRIPT.replace("if((", "Escape(lights[q]);if(("),
            SCRIPT.replace("Destroy(lights[q]);", "Destroy(lights[p]);"),
            SCRIPT.replace("Destroy(lights[q]);", "Destroy(lights[q]);Reward();"),
            SCRIPT.replace("lights[q]!=null", "lights[q]==null"),
        ] {
            assert!(sites(SCRIPT, &source).is_empty());
            assert!(sites(&source, SCRIPT).is_empty());
        }
    }
}
