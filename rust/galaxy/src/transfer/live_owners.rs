//! Resolve live control parents from Recovery AST sites, preserving the
//! distinction between literal cells and projections of child loop indices.
pub mod children;
use super::{Axes, Names, Routes};
use std::collections::{HashMap, HashSet};

type Sites = Vec<(String, String, String)>;
type Windows = HashMap<String, Names>;
type Projections = HashMap<(String, String), HashSet<Option<Vec<Selector>>>>;
pub type Dimensions = HashMap<String, Axes>;

#[derive(Debug, Hash, Eq, PartialEq, Clone)]
pub enum Selector {
    Literal(String),
    Axis(usize),
}

#[derive(Default)]
pub struct Evidence {
    pub sites: Sites,
    pub windows: Sites,
    pub registered: Vec<(String, String, usize)>,
    pub cells: Vec<(String, String, usize)>,
    pub dialogs: HashMap<usize, String>,
    pub globals: Routes,
    pub whole: Names,
    pub excluded: Names,
    pub invalid: Names,
    pub bad_windows: Names,
    pub external: Names,
    pub aliases: HashMap<usize, String>,
    pub callers: Vec<(usize, String, String)>,
    pub parameters: Vec<(usize, String, Vec<Selector>, String)>,
    pub indices: Vec<(String, String, Option<Vec<Selector>>)>,
}

struct Field {
    path: String,
    kind: String,
    axes: Axes,
}

type Fields = HashMap<String, Field>;

fn root(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap()
}

fn only<T>(values: &HashSet<T>) -> Option<&T> {
    if values.len() == 1 {
        values.iter().next()
    } else {
        None
    }
}

fn project(
    parent: &Field,
    child: &Field,
    choices: &HashSet<Option<Vec<Selector>>>,
) -> Option<String> {
    let selectors = only(choices)?.as_ref()?;
    if selectors.is_empty() || selectors.len() != parent.axes.len() {
        return None;
    }
    let mut parts = parent.path.split('[');
    let mut projected = parts.next()?.to_owned();
    for (selector, (_, bound)) in selectors.iter().zip(&parent.axes) {
        let size = bound.parse::<u32>().ok()?;
        let index = match selector {
            Selector::Literal(key) => {
                let value = key.parse::<u32>().ok()?;
                if !child.axes.is_empty()
                    || key.len() > 9
                    || value.to_string() != *key
                    || value >= size
                {
                    return None;
                }
                key
            }
            Selector::Axis(i) => {
                let (cursor, limit) = child.axes.get(*i)?;
                if limit.parse::<u32>().ok()? > size {
                    return None;
                }
                cursor
            }
        };
        let suffix = parts.next()?.split_once(']')?.1;
        projected.push_str(&format!("[{index}]{suffix}"));
    }
    parts.next().is_none().then_some(projected)
}

impl Evidence {
    fn candidates(
        &self,
        inventory: Vec<(String, String, String)>,
        mut dimensions: Dimensions,
    ) -> Fields {
        let safe: HashSet<&str> = self
            .windows
            .iter()
            .map(|(name, _, _)| name.as_str())
            .filter(|name| name.contains("[]") && !self.bad_windows.contains(*name))
            .collect();
        let excluded = |key: &str| {
            self.excluded.contains(key) || (self.invalid.contains(key) && !safe.contains(key))
        };
        let mut fields = Fields::new();
        for (path, name, kind) in inventory {
            let r = root(&name);
            let Some(global) = self.globals.get(r) else {
                continue;
            };
            if !matches!(kind.as_str(), "Control" | "Dialog")
                || matches!(r, "k" | "p" | "mask")
                || excluded(r)
                || excluded(&name)
            {
                continue;
            }
            let invalid = if name.contains('.') {
                self.whole.contains(r)
            } else {
                global != "int"
            };
            if invalid {
                continue;
            }
            let axes = dimensions.remove(&path).unwrap_or_default();
            fields.insert(name, Field { path, kind, axes });
        }
        fields
    }

    /// LastCreated can have multiple readers for one allocation. Match the
    /// entire multiset of registrations before treating a cell as unique.
    fn fixed_windows(&self, fields: &Fields, windows: &mut Windows) {
        if self.dialogs.is_empty() {
            return;
        }
        let slots: HashMap<_, _> = self
            .cells
            .iter()
            .map(|(name, index, pos)| ((name, pos), index))
            .collect();
        let mut writes: HashMap<_, Vec<_>> = HashMap::new();
        for (name, kind, pos) in &self.registered {
            if kind == "Dialog" {
                writes
                    .entry(name)
                    .or_default()
                    .push(slots.get(&(name, pos)).copied());
            }
        }
        let mut sites: HashMap<_, Vec<_>> = HashMap::new();
        for (i, (name, kind, origin)) in self.sites.iter().enumerate() {
            if kind == "Dialog" {
                sites
                    .entry(name)
                    .or_default()
                    .push((origin, self.dialogs.get(&i)));
            }
        }
        for (name, mut observed) in writes {
            let Some(base) = name.strip_suffix("[]") else {
                continue;
            };
            let Some(field) = fields.get(name) else {
                continue;
            };
            let Some(sites) = sites.get(name) else {
                continue;
            };
            if field.kind != "Dialog"
                || field.axes.len() != 1
                || sites.len() != observed.len()
                || sites
                    .iter()
                    .any(|(origin, slot)| !origin.starts_with('#') || slot.is_none())
            {
                continue;
            }
            let mut cells: Vec<_> = sites.iter().map(|(_, slot)| *slot).collect();
            cells.sort_unstable();
            observed.sort_unstable();
            if cells != observed {
                continue;
            }
            let Ok(size) = field.axes[0].1.parse::<u32>() else {
                continue;
            };
            let mut origins: HashMap<&String, HashSet<&String>> = HashMap::new();
            let mut slots: HashMap<&String, HashSet<&String>> = HashMap::new();
            for &(origin, slot) in sites {
                let Some(slot) = slot else { continue };
                origins.entry(slot).or_default().insert(origin);
                slots.entry(origin).or_default().insert(slot);
            }
            for (slot, set) in origins {
                let Some(&origin) = only(&set) else { continue };
                if slots[origin].len() != 1
                    || slot.len() > 9
                    || !slot.bytes().all(|b| b.is_ascii_digit())
                    || !slot.parse::<u32>().is_ok_and(|n| n < size)
                {
                    continue;
                }
                let path = format!("{base}[{slot}]");
                windows
                    .entry(origin.clone())
                    .or_default()
                    .insert(path.clone());
                windows.entry(path.clone()).or_default().insert(path);
            }
        }
    }

    fn projections(&mut self) -> Result<Projections, String> {
        let mut projections = Projections::new();
        for (child, parent, indices) in self.indices.drain(..) {
            projections
                .entry((child, parent))
                .or_default()
                .insert(indices.filter(|v| !v.is_empty()));
        }
        let external: HashSet<_> = self
            .sites
            .iter()
            .filter(|(field, kind, _)| kind == "Dialog" && self.external.contains(root(field)))
            .map(|(_, _, tag)| tag)
            .collect();
        for (id, parent, helper) in &self.callers {
            let (field, role, owner) = self.sites.get(*id).ok_or("invalid caller site")?;
            if !external.contains(parent)
                && role == "Control"
                && owner == "?"
                && !self.external.contains(helper)
                && !self.external.contains(root(field))
            {
                self.aliases.entry(*id).or_insert_with(|| parent.clone());
            }
        }
        for (id, parent, axes, helper) in &self.parameters {
            let (field, _, _) = self.sites.get(*id).ok_or("invalid parameter site")?;
            if self.aliases.contains_key(id)
                || [helper.as_str(), root(parent), root(field)]
                    .iter()
                    .any(|s| self.external.contains(*s))
            {
                continue;
            }
            self.aliases.insert(*id, parent.clone());
            projections
                .entry((field.clone(), parent.clone()))
                .or_default()
                .insert(Some(axes.clone()));
        }
        Ok(projections)
    }

    pub fn resolve(
        mut self,
        inventory: Vec<(String, String, String)>,
        dimensions: Dimensions,
    ) -> Result<Vec<(String, String)>, String> {
        let fields = self.candidates(inventory, dimensions);
        let projections = self.projections()?;
        let mut origins = Windows::new();
        let mut order = vec![];
        for (i, (name, kind, origin)) in self.sites.iter().chain(&self.windows).enumerate() {
            if fields.get(name).is_none_or(|f| f.kind != *kind) {
                continue;
            }
            let owner = if kind == "Control" {
                self.aliases.get(&i).unwrap_or(origin)
            } else {
                origin
            };
            let choices = origins.entry(name.clone()).or_default();
            if choices.is_empty() {
                order.push(name);
            }
            choices.insert(owner.clone());
        }
        let mut windows = Windows::new();
        for (name, owners) in &origins {
            if fields[name].kind != "Dialog" {
                continue;
            }
            if let Some(site) = only(owners).filter(|site| site.starts_with('#')) {
                if !name.contains("[]") {
                    windows
                        .entry(site.clone())
                        .or_default()
                        .insert(name.clone());
                }
                windows
                    .entry(name.clone())
                    .or_default()
                    .insert(name.clone());
            }
        }
        self.fixed_windows(&fields, &mut windows);
        let mut resolved = vec![];
        for name in order {
            let child = &fields[name];
            if child.kind != "Control" {
                continue;
            }
            if let Some(parent) =
                parent_of(name, child, &origins[name], &windows, &fields, &projections)
            {
                resolved.push((child.path.clone(), parent));
            }
        }
        Ok(resolved)
    }
}

fn parent_of(
    name: &str,
    child: &Field,
    owners: &Names,
    windows: &Windows,
    fields: &Fields,
    projections: &Projections,
) -> Option<String> {
    let project_to = |parent: &String| {
        project(
            fields.get(parent)?,
            child,
            projections.get(&(name.to_owned(), parent.clone()))?,
        )
    };
    if let Some(owner) = only(owners) {
        if child.axes.is_empty()
            && owner.contains("[]")
            && fields.get(owner).is_some_and(|f| f.kind == "Dialog")
        {
            let exact = project_to(owner)?;
            return (only(windows.get(&exact)?)? == &exact).then_some(exact);
        }
    }
    let mut common = None;
    for site in owners {
        let parent = only(windows.get(site)?)?;
        if common.is_some_and(|p| p != parent) {
            return None;
        }
        common = Some(parent);
    }
    let parent = common?;
    if !parent.contains("[]") {
        return Some(parent.clone());
    }
    if only(owners) != Some(parent) {
        return None;
    }
    project_to(parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(path: &str, axes: &[(&str, &str)]) -> Field {
        Field {
            path: path.into(),
            kind: "Dialog".into(),
            axes: axes
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        }
    }
    #[test]
    fn permuted_axes_are_simultaneous_and_bounded() {
        let parent = field("gv_a[i0].page[i1]", &[("i0", "8"), ("i1", "3")]);
        let child = field("gv_choice[i0][i1]", &[("i0", "3"), ("i1", "8")]);
        let mut choices = HashSet::from([Some(vec![Selector::Axis(1), Selector::Axis(0)])]);
        assert_eq!(
            project(&parent, &child, &choices).as_deref(),
            Some("gv_a[i1].page[i0]")
        );
        choices.insert(None);
        assert!(project(&parent, &child, &choices).is_none());
        let bad = HashSet::from([Some(vec![Selector::Axis(0), Selector::Axis(1)])]);
        assert!(project(&parent, &child, &bad).is_none());
    }
    #[test]
    fn literal_sites_require_a_unique_allocation_and_matching_registration() {
        let mut facts = Evidence::default();
        let fields = Fields::from([("d[]".into(), field("d[i0]", &[("i0", "4")]))]);
        let mut windows = Windows::new();
        for i in 0..2 {
            facts
                .sites
                .push(("d[]".into(), "Dialog".into(), "#1".into()));
            facts.registered.push(("d[]".into(), "Dialog".into(), i));
            facts.cells.push(("d[]".into(), "2".into(), i));
            facts.dialogs.insert(i, "2".into());
        }
        facts.fixed_windows(&fields, &mut windows);
        assert_eq!(windows["#1"], Names::from(["d[2]".into()]));
        windows.clear();
        facts.dialogs.insert(1, "3".into());
        facts.fixed_windows(&fields, &mut windows);
        assert!(windows.is_empty());
        facts.cells[1].1 = "3".into();
        facts.fixed_windows(&fields, &mut windows);
        assert!(windows.is_empty());
    }
}
