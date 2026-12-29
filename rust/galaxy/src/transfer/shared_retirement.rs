//! Analyze a shared dialog as a closed ownership graph before retiring it.
//! Never arm a parent for destruction while an unaccounted child may exist.
use super::{
    shared_routes::{Evidence, Routes},
    Names,
};
use crate::keys::binding_key;
use std::collections::{HashMap, HashSet};

pub struct Item {
    pub name: String,
    pub parent: String,
    pub callback: String,
    pub host: String,
    pub single: bool,
    pub decorated: bool,
    pub caption: bool,
    pub constructor: String,
    pub data: Evidence,
    pub known: bool,
}
impl Item {
    fn path(&self) -> String {
        if self.single {
            self.name.clone()
        } else {
            format!("{}[i0]", self.name)
        }
    }
    fn static_window(&self) -> bool {
        self.data.setters.iter().all(|(m, _)| {
            matches!(
                m.as_str(),
                "DialogSetVisible" | "DialogSetImageVisible" | "DialogSetFullscreen"
            )
        })
    }
}
pub fn reserved(name: &str) -> bool {
    matches!(
        name,
        "slot"
            | "bit"
            | "key"
            | "value"
            | "issue"
            | "layout"
            | "phase"
            | "row"
            | "membership"
            | "id"
            | "empty"
            | "channel"
    )
}
#[derive(Default)]
pub struct State {
    pub present: Names,
    pub windows: Names,
    pub hosts: Names,
    pub artwork: Names,
    pub stock: Names,
    pub owners: Names,
    pub buttons: Names,
    pub checkboxes: Names,
    pub startup: Names,
    pub excluded: Names,
}
#[derive(Default)]
pub struct Effects {
    pub makers: Vec<String>,
    pub writes: Names,
    pub read: bool,
    pub opaque: bool,
}
#[derive(Default)]
pub struct Facts {
    pub effects: HashMap<String, Effects>,
    pub origins: HashMap<String, Vec<String>>,
}
#[derive(Default)]
pub struct Update {
    pub close: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub boxes: Names,
    pub lists: HashMap<String, (String, usize)>,
    pub changes: Vec<Child>,
}
pub struct Child {
    pub path: String,
    pub dependency: String,
    pub art: Option<Art>,
}
pub struct Art {
    pub kind: &'static str,
    pub parent: String,
    pub owner: String,
}
impl Update {
    fn retire(
        &mut self,
        path: &str,
        future: String,
        callback: &str,
        children: usize,
        scalar: bool,
    ) {
        if scalar {
            self.notes
                .push(format!("SharedWindow49\tDialog\t{path}\t1"));
        }
        self.close.push((path.to_owned(), future));
        self.notes.push(format!(
            "SharedRetire49\tDialog\t{path}\t{callback}\t{children}"
        ));
    }
    fn require_parent(&mut self, parent: &str, path: String, kind: Option<&'static str>) {
        let key = binding_key(parent, "Dialog");
        let art = kind.map(|kind| {
            let owner = galaxy!("SharedUIOwner")
                .replace("@key", &binding_key(&path, "Control"))
                .replace("@count", "1")
                .replace("@handle", &format!("UMSF47_Probe{key}()"));
            self.notes
                .push(format!("SharedOwnerCheck\tControl\t{path}\t{parent}"));
            self.notes
                .push(format!("DerivedArt50\tControl\t{path}\t{parent}\t{kind}"));
            Art {
                kind,
                parent: parent.into(),
                owner,
            }
        });
        self.changes.push(Child {
            path,
            dependency: format!(" || (mask==0 && UMS_LoadInt(\"{key}Slots47\")>1)"),
            art,
        });
    }
}
impl Facts {
    fn overlay(&self, item: &Item) -> Option<&'static str> {
        if item.decorated || item.caption {
            return None;
        }
        let data = &item.data;
        match (item.single, item.constructor.as_str()) {
            (true, "libNtve_gf_CreateDialogItemLabel") => {
                let e = self.effects.get(&item.name)?;
                let valid = e.makers.as_slice() == [item.constructor.as_str()]
                    && !e.read
                    && !e.opaque
                    && e.writes.iter().all(|w| w == "DialogControlSetVisible")
                    && data.args.iter().rev().nth(1).is_some_and(|v| v == "false")
                    && data.setters.iter().all(|(name, args)| {
                        name == "DialogControlSetVisible"
                            && args.first().is_some_and(|v| v == "PlayerGroupAll()")
                    });
                valid.then_some("Label")
            }
            (false, "libNtve_gf_CreateDialogItemImage") => {
                let [(full, a), (fade, b)] = data.setters.as_slice() else {
                    return None;
                };
                (item.known
                    && data.effects.iter().all(|w| w == "initialize")
                    && full == "DialogControlSetFullDialog"
                    && a.as_slice() == ["PlayerGroupAll()", "true"]
                    && fade == "DialogControlFadeTransparency"
                    && b.get(..2)
                        .is_some_and(|args| args == ["PlayerGroupAll()", "0.0"]))
                .then_some("Image")
            }
            _ => None,
        }
    }
}
enum Family {
    Array,
    Derived,
    Named,
}
impl State {
    fn array(
        &self,
        window: &Item,
        children: &[&Item],
        future: String,
        routes: &Routes,
        out: &mut Update,
    ) {
        let parent = window.path();
        if !self.windows.contains(&parent)
            || children.iter().any(|c| !self.owners.contains(&c.path()))
        {
            return;
        }
        out.retire(&parent, future, &window.callback, children.len(), false);
        for child in children.iter().filter(|c| c.known) {
            let path = child.path();
            let data = &child.data;
            if child.decorated
                && data.raw
                && data.args == ["c_triggerControlTypeCheckBox"]
                && data
                    .setters
                    .iter()
                    .all(|(_, args)| args.first().is_some_and(|v| v == "PlayerGroupAll()"))
            {
                if let Some((callback, handle)) = routes.checkbox(&child.name, data) {
                    out.boxes.insert(path.clone());
                    out.notes.push(format!(
                        "SharedCheck49\tControl\t{path}\t{parent}\t{callback}\t{handle}"
                    ));
                }
            }
            let spec = data.list();
            if spec.is_some() || self.checkboxes.contains(&path) || out.boxes.contains(&path) {
                out.require_parent(&parent, path.clone(), None);
            }
            if let Some((kind, n)) = spec {
                out.notes.push(format!(
                    "SharedList50\tControl\t{path}\t{parent}\t{kind}\t{n}"
                ));
                out.lists.insert(path, (kind, n));
            }
        }
    }
    fn derived(
        &self,
        window: &Item,
        path: &str,
        children: &[&Item],
        facts: &Facts,
        initialized: bool,
    ) -> Option<Vec<(String, &'static str)>> {
        if !self.hosts.contains(path) {
            return None;
        }
        let mut anchored = false;
        let mut art = vec![];
        for child in children {
            let field = child.path();
            if self.buttons.contains(&field) {
                let [owner] = facts.origins.get(&child.name)?.as_slice() else {
                    return None;
                };
                if owner != &window.callback {
                    return None;
                }
                anchored = true;
            } else {
                if (!initialized && child.data.effects.iter().any(|v| v == "initialize"))
                    || self.excluded.contains(&child.name)
                    || self.stock.contains(&field)
                {
                    return None;
                }
                art.push((field, facts.overlay(child)?));
            }
        }
        (anchored && !art.is_empty()).then_some(art)
    }
    fn named(&self, window: &Item, children: &[&Item]) -> Option<Vec<String>> {
        let host = &window.host;
        if reserved(host)
            || !window.single
            || window.name != format!("#{host}")
            || window.constructor != "DialogCreate"
        {
            return None;
        }
        let mut anchored = false;
        let mut art = vec![];
        for child in children {
            let path = child.path();
            if !self.owners.contains(&path) {
                return None;
            }
            if self.buttons.contains(&path) {
                anchored = true;
            } else if self.artwork.contains(&path) {
                art.push(path);
            } else {
                return None;
            }
        }
        art.sort();
        anchored.then_some(art)
    }
    pub fn plan(&self, items: &[Item], facts: &Facts, routes: &Routes, source: &str) -> Update {
        let mut by_parent: HashMap<&str, Vec<&Item>> = HashMap::new();
        let mut declarations = HashSet::new();
        let mut ambiguous = HashSet::new();
        for row in items {
            if !declarations.insert(&row.name) {
                ambiguous.insert(&row.name);
            }
            if !row.parent.is_empty() {
                by_parent.entry(&row.parent).or_default().push(row);
            }
        }
        let mut out = Update::default();
        // Keep the established declaration and bank-signature order.
        for phase in [Family::Array, Family::Derived, Family::Named] {
            for window in items
                .iter()
                .filter(|w| !w.callback.is_empty() && w.parent.is_empty())
            {
                if !self.startup.contains(&window.callback) || ambiguous.contains(&window.name) {
                    continue;
                }
                let path = match phase {
                    Family::Array if !window.name.starts_with('#') && !window.single => {
                        window.path()
                    }
                    Family::Derived
                        if window.name.starts_with('#')
                            && window.host.is_empty()
                            && window.static_window() =>
                    {
                        format!(
                            "umsHost47{}[i0]",
                            binding_key(&format!("{}[i0]", &window.name[1..]), "Control")
                        )
                    }
                    Family::Named if !window.host.is_empty() && window.static_window() => {
                        window.host.clone()
                    }
                    _ => continue,
                };
                if !self.present.contains(&path) {
                    continue;
                }
                let future = format!("umsFuture{}", binding_key(&path, "Dialog"));
                if source.contains(&future) || self.excluded.contains(&future) {
                    continue;
                }
                let children = by_parent
                    .get(window.name.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                if children
                    .iter()
                    .any(|c| ambiguous.contains(&c.name) || !self.present.contains(&c.path()))
                {
                    continue;
                }
                match phase {
                    Family::Array => self.array(window, children, future, routes, &mut out),
                    Family::Derived => {
                        if let Some(art) =
                            self.derived(window, &path, children, facts, routes.startup)
                        {
                            out.retire(&path, future, &window.callback, children.len(), true);
                            for (child, kind) in art {
                                out.require_parent(&path, child, Some(kind));
                            }
                        }
                    }
                    Family::Named => {
                        if let Some(art) = self.named(window, children) {
                            out.retire(&path, future, &window.callback, children.len(), true);
                            for child in art {
                                out.require_parent(&path, child, None);
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(name: &str, parent: &str) -> Item {
        Item {
            name: name.into(),
            parent: parent.into(),
            host: String::new(),
            callback: if parent.is_empty() {
                "setup".into()
            } else {
                String::new()
            },
            single: false,
            decorated: false,
            caption: false,
            constructor: "DialogCreate".into(),
            known: true,
            data: Evidence {
                raw: false,
                args: vec![],
                setters: vec![],
                effects: vec![],
                parent: vec![],
            },
        }
    }
    #[test]
    fn one_missing_owner_or_duplicate_blocks_retirement() {
        let mut state = State::default();
        state.startup.insert("setup".into());
        state.windows.insert("d[i0]".into());
        state.present = Names::from(["d[i0]".into(), "a[i0]".into(), "b[i0]".into()]);
        let mut rows = vec![item("d", ""), item("b", "d"), item("a", "d")];
        let run =
            |s: &State, items: &[Item]| s.plan(items, &Facts::default(), &Routes::default(), "");
        state.owners.insert("a[i0]".into());
        assert!(run(&state, &rows).close.is_empty());
        state.owners.insert("b[i0]".into());
        assert_eq!(run(&state, &rows).close.len(), 1);
        rows.push(item("a", "d"));
        assert!(run(&state, &rows).close.is_empty());
    }
    #[test]
    fn missing_or_incompatible_broadcast_keeps_whole_overlay_live() {
        let mut state = State::default();
        let host = format!("umsHost47{}[i0]", binding_key("press[i0]", "Control"));
        state.present = Names::from([host.clone(), "press[i0]".into(), "text".into()]);
        state.startup.insert("setup".into());
        state.hosts.insert(host);
        state.buttons.insert("press[i0]".into());
        let mut label = item("text", "#press");
        label.single = true;
        label.constructor = "libNtve_gf_CreateDialogItemLabel".into();
        label.data.args = vec!["false".into(), "0".into()];
        let mut facts = Facts::default();
        facts.effects.insert(
            "text".into(),
            Effects {
                makers: vec![label.constructor.clone()],
                ..Default::default()
            },
        );
        let rows = [item("#press", ""), item("press", "#press"), label];
        let run = |f: &Facts| state.plan(&rows, f, &Routes::default(), "");
        assert!(run(&facts).notes.is_empty());
        facts.origins.insert("press".into(), vec!["setup".into()]);
        assert_eq!(run(&facts).changes.len(), 1);
        facts.origins.get_mut("press").unwrap().push("other".into());
        assert!(run(&facts).notes.is_empty());
    }
}
