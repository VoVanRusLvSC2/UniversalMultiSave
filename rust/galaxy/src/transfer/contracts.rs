//! Refine UI evidence without mistaking a constructor for a complete restore.
//! Only origin-bearing candidates can be reused by subsequent proof passes.
use super::{Names, Routes};
use std::collections::{BTreeMap, HashMap};

pub fn unique_slots<T: Eq>(
    items: impl IntoIterator<Item = (usize, String, T)>,
    allowed: &[T],
) -> BTreeMap<String, usize> {
    // Check *all* origins for collisions before filtering. Another pass may
    // own the same path even when it did not request this proof kind.
    let mut seen = BTreeMap::new();
    for (index, path, origin) in items {
        seen.entry(path)
            .and_modify(|slot| *slot = None)
            .or_insert(Some((index, origin)));
    }
    seen.into_iter()
        .filter_map(|(name, slot)| {
            let (index, origin) = slot?;
            allowed.contains(&origin).then_some((name, index))
        })
        .collect()
}

#[derive(Debug, PartialEq)]
pub enum Change {
    Text(String),
    Rebuild(String, String),
    Surviving(String, String),
}
use Change::*;

pub struct Row<'a> {
    kind: &'a str,
    path: &'a str,
    detail: &'a str,
}
impl<'a> Row<'a> {
    pub fn parse(line: &'a str) -> Option<Self> {
        let mut parts = line.strip_prefix("Partial\t")?.splitn(3, '\t');
        let kind = parts.next()?;
        if !matches!(kind, "Control" | "Dialog") {
            return None;
        }
        Some(Self {
            kind,
            path: parts.next()?,
            detail: parts.next()?,
        })
    }
    fn ordinary_control(&self) -> bool {
        self.kind == "Control" && self.detail == "Existing control"
    }
    fn render(&self, status: &str, detail: &str) -> Change {
        Text(format!("{status}\t{}\t{}\t{detail}", self.kind, self.path))
    }
    pub fn layout(&self, sizes: &HashMap<String, usize>) -> Option<Change> {
        if !self.ordinary_control() {
            return None;
        }
        let size = sizes.get(self.path)?;
        Some(self.render("Partial",&format!("Stock layout with {size} binding rules. Internal template properties are not verified.")))
    }
    pub fn live(
        &self,
        owners: &Routes,
        kinds: &Routes,
        displaced: &HashMap<String, usize>,
    ) -> Option<Change> {
        if !self.ordinary_control() {
            return None;
        }
        let path = self.path;
        let parent = owners.get(path)?;
        let Some(kind) = kinds.get(path) else {
            return Some(Surviving(path.into(),format!("Check parent {parent} on surviving handles. No independent control constructor proven.")));
        };
        let label = if kind.starts_with("UMSF48_Cell") {
            "controls by index"
        } else {
            kind
        };
        let mut detail = format!("Recreate {label} under {parent}. ");
        if kind == "c_triggerControlTypeLabel" {
            detail +=
                "Writeout settings tracked. Animated text may restart from the first character. ";
        }
        if let Some(count) = displaced.get(path) {
            detail += &format!("Track visible predecessors at {count} assignments. ");
        }
        detail +=
            "Only observed properties are replayed. Event bindings require separate verification.";
        Some(self.render("Partial", &detail))
    }
}

#[derive(Default)]
pub struct Shared {
    pub recipes: Names,
    pub artwork: Routes,
    pub derived_art: Names,
    pub lists: Names,
    pub edits: Names,
    pub seat_captions: Names,
    pub native_labels: Names,
    pub labels: Names,
    pub buttons: Names,
    pub checkboxes: Names,
    pub retired: Names,
    pub windows: Names,
}
impl Shared {
    fn describe(&self, row: &Row) -> Option<Change> {
        let p = row.path;
        if row.kind == "Control" {
            if let Some(subtype) = self.artwork.get(p) {
                let detail = if self.derived_art.contains(p) {
                    format!("Shared overlay {subtype}. Sibling consensus, membership, placement, retirement and mapped properties checked. Localized text verified by payload presence.")
                } else {
                    format!("Shared scalar {subtype}. Named window, single writer, future retirement, membership, placement and seat journal checked. Localized text verified by payload presence.")
                };
                return Some(row.render("Supported", &detail));
            }
            for (paths,detail) in [
            (&self.lists,"Shared fixed list. Factory, owner, membership, placement, row count and selection checked. Localized labels verified by presence."),
            (&self.edits,"Shared native edit box. Seat membership, owner, placement, flags and live edit text checked."),
            (&self.seat_captions,"Shared label with per-player captions. Factory, owner, membership, placement and style checked. Localized text verified by presence."),
            (&self.native_labels,"Shared native label. Static constructor, owner, seat aliases, future retirement and placement checked. Localized text verified by presence."),
            (&self.labels,"Shared stock label. Factory, membership, owner, placement, style, tint and seat flags checked. Localized text verified by presence."),
            (&self.buttons,"Shared stock button. Membership, owner, layout, seat flags and declared click routes checked. Text verified by presence."),
            (&self.checkboxes,"Shared stock checkbox. Factory, membership, owner, placement, checked state, seat flags and wildcard event route checked.")] {
                if paths.contains(p){return Some(row.render("Supported",detail));}
            }
        } else if self.retired.contains(p) {
            return Some(row.render("Supported","Closed shared window. Constructor, alias roster, future retirement, mapped visibility and geometry checked. Children audited individually."));
        } else if self.windows.contains(p) {
            return Some(row.render("Partial","Shared aliases, empty cells, mapped visibility and fullscreen checked. Future window retirement not proven."));
        }
        self.recipes.contains(p).then(|| {
            row.render(
                "Partial",
                "Shared constructor and seat state. Unobserved template properties excluded.",
            )
        })
    }
}
#[derive(Default)]
pub struct Inventory {
    pub shared: Shared,
    pub parents: Routes,
    pub builders: Names,
    pub eligible: Names,
    pub private: Names,
    pub panels: HashMap<String, Vec<String>>,
    pub staged: Routes,
    pub verified: HashMap<String, (String, usize)>,
}
impl Inventory {
    pub fn describe(&self, row: &Row) -> Option<Change> {
        if let Some(shared) = self.shared.describe(row) {
            return Some(shared);
        }
        let path = row.path;
        if row.ordinary_control() {
            let parent = self.parents.get(path)?;
            if let Some(kind) = self.staged.get(path) {
                let kind = kind.strip_prefix("staged_").unwrap_or(kind);
                let detail = match kind {
                    "label" => "Caption presence and style checked against the journal.",
                    "image" => "Artwork uses the setter journal.",
                    _ => "Static constructor arguments.",
                };
                return Some(row.render("Supported",&format!("Staged private startup {kind} under {parent}. Parent, dimensions and fade checked. {detail}")));
            }
            if let Some((kind, writes)) = self.verified.get(path) {
                let detail=match kind.as_str(){
                    "label"=>format!("Private startup label under {parent}. Localized caption captured for active seats, {writes} text writes. No writeout."),
                    "button"=>format!("Private startup button under {parent}. Immutable constructor, parent and per-player enabled and visible flags checked."),
                    _=>return None,
                };
                return Some(row.render("Supported", &detail));
            }
            return Some(Rebuild(path.into(),format!("Recreate under {parent}, verify parent. Standard enabled and visible flags checked per player. Unobserved template properties excluded.")));
        }
        if row.kind != "Dialog" {
            return None;
        }
        if let Some(members) = self.panels.get(path) {
            // A shared child may own opaque template state. Require the exact
            // parent as well, even when a sibling has the same local name.
            if self.private.contains(path)
                && !members.is_empty()
                && members.iter().all(|child| {
                    self.verified.get(child).is_some_and(|(kind, _)| {
                        matches!(kind.as_str(), "label" | "button")
                            || self.staged.get(child) == Some(kind)
                    }) && !self.shared.recipes.contains(child)
                        && self.parents.get(child).map(String::as_str) == Some(path)
                })
            {
                return Some(row.render("Supported",&format!("Private startup window with {} controls. Stable constructor, visibility, background and complete child ownership.",members.len())));
            }
        }
        (row.detail=="Existing window" && self.eligible.contains(path) && self.builders.contains(path)).then(||row.render("Partial","Window constructor available. Only observed properties and tracked children can be replayed."))
    }
}

/// Player image witnesses are atomic. An ambiguous slot or a more specific
/// diagnostic disqualifies both members. Never use a stale row index twice.
pub fn images(rows: &mut [String], pairs: Vec<(String, String, Vec<String>)>) -> Vec<String> {
    let mut keys = HashMap::new();
    for (i, line) in rows.iter().enumerate() {
        let Some(row) = Row::parse(line) else {
            continue;
        };
        if row.ordinary_control() || (row.kind == "Dialog" && row.detail == "Existing window") {
            keys.entry((row.kind.to_owned(), row.path.to_owned()))
                .and_modify(|slot| *slot = None)
                .or_insert(Some(i));
        }
    }
    let mut seen = Names::new();
    let mut duplicates = Names::new();
    for (_, image, _) in &pairs {
        if !seen.insert(image.clone()) {
            duplicates.insert(image.clone());
        }
    }
    let mut notes = vec![];
    for (panel, image, writes) in pairs {
        if duplicates.contains(&image) {
            continue;
        }
        let Some(&Some(window)) = keys.get(&("Dialog".into(), panel.clone())) else {
            continue;
        };
        let Some(&Some(child)) = keys.get(&("Control".into(), image.clone())) else {
            continue;
        };
        rows[window]=format!("Supported\tDialog\t{panel}\tPlayer window with private image {image}. Startup cursor, construction phase, geometry, background and visibility checked.");
        rows[child]=format!("Supported\tControl\t{image}\tRaw image under {panel}. Seat ownership, dimensions, flags and artwork journal checked.");
        notes.push(format!(
            "PlayerImageWrites\t{panel}\t{image}\t{}",
            writes.join(",")
        ));
        if writes.iter().any(|w| w == "DialogControlFadeTransparency") {
            notes.push(format!("Estimated\tControl.Fade\t{image}\tInterpolated transparency. Saved target and remaining time checked."));
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_and_reindexed_candidates() {
        let rows = [
            (4, "a".to_string(), 1),
            (6, "a".into(), 2),
            (8, "b".into(), 1),
        ];
        assert_eq!(unique_slots(rows, &[1]), BTreeMap::from([("b".into(), 8)]));
    }
    #[test]
    fn private_parent_requires_each_typed_child() {
        let mut data = Inventory::default();
        data.private.insert("owner".into());
        data.panels.insert("owner".into(), vec!["x".into()]);
        let row = Row::parse("Partial\tDialog\towner\tExisting window").unwrap();
        data.verified.insert("x".into(), ("label".into(), 0));
        data.parents.insert("x".into(), "elsewhere".into());
        assert_eq!(data.describe(&row), None);
        data.parents.insert("x".into(), "owner".into());
        assert!(matches!(data.describe(&row),Some(Text(s)) if s.starts_with("Supported\tDialog")));
        data.verified.insert("x".into(), ("opaque".into(), 0));
        assert_eq!(data.describe(&row), None);
        data.shared.buttons.insert("owner".into());
        assert_eq!(data.describe(&row), None);
        assert!(Row::parse("Unsupported\tControl\tx\tExisting control").is_none());
    }
    #[test]
    fn image_requires_distinct_matching_endpoints() {
        let mut rows: Vec<String> = vec![
            "Partial\tDialog\tp\tExisting window".into(),
            "Partial\tControl\tx\tExisting control".into(),
        ];
        let pair = (
            "p".into(),
            "x".into(),
            vec!["DialogControlFadeTransparency".into()],
        );
        rows.push(rows[1].clone());
        assert!(images(&mut rows, vec![pair.clone()]).is_empty());
        rows.pop();
        assert_eq!(images(&mut rows, vec![pair.clone()]).len(), 2);
        assert!(rows.iter().all(|r| r.starts_with("Supported")));
        assert!(images(&mut rows, vec![pair]).is_empty());
    }
}
