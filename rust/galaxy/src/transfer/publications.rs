//! Match published IDs in the final map and extracted workers to the author's
//! allocation sites. All offsets are Unicode scalar offsets in the combined
//! script. A failed family must leave previously reserved ranges untouched.
use super::{owners::indexed, pair_history::valid_axis, shape};
use crate::{keys::binding_key, source::ScalarText, templates::sections};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

pub type Edits = BTreeMap<usize, (usize, String)>;
pub type Occupied = HashSet<usize>;

pub fn early_handoff(
    source: &str,
    edits: &mut Edits,
    path: &str,
    prefix: &[&str],
    arg: usize,
) -> Option<()> {
    let key = binding_key(path, "Dialog");
    let wrapper = format!(r#"UMSF50_Publish("{key}",{path},"#);
    let mut claims = edits.iter().filter(|(_, (_, code))| code == &wrapper);
    let (&at, _) = claims.next()?;
    if claims.next().is_some() {
        return None;
    }
    let tokens = crate::tokens(source).collect::<Result<Vec<_>, _>>().ok()?;
    let rhs = tokens.binary_search_by_key(&at, |t| t.start).ok()?;
    let from = (rhs + 4).checked_sub(prefix.len())?;
    let actual = tokens
        .get(from..rhs + 4)?
        .iter()
        .map(|t| t.text)
        .collect::<Vec<_>>();
    if !super::art_order::matches(&actual, &super::art_order::fingerprint(prefix), false)
        || actual.get(arg..arg + 3)? != ["DialogLastCreated", "(", ")"]
    {
        return None;
    }
    let pos = tokens[from + arg].start;
    let end = tokens[from + arg + 2].end;
    if edits.contains_key(&pos) {
        return None;
    }
    edits.remove(&at);
    edits.insert(pos, (end, wrapper));
    Some(())
}

struct Control {
    axis: String,
    parent: String,
    start: usize,
    end: usize,
}

#[derive(Default)]
pub struct Sites {
    getters: HashMap<usize, Option<(usize, bool)>>,
    buttons: HashMap<String, Option<Vec<Control>>>,
    dialogs: HashMap<String, Option<(usize, usize)>>,
}

impl Sites {
    pub fn call(&mut self, start: usize, end: usize, control: bool) {
        self.getters
            .entry(start)
            .and_modify(|v| *v = None)
            .or_insert(Some((end, control)));
    }
    pub fn window(&mut self, name: String, start: usize) {
        let site = match self.getters.get(&start) {
            Some(Some((end, false))) if *end > start => Some((start, *end)),
            _ => None,
        };
        self.dialogs
            .entry(name)
            .and_modify(|v| *v = None)
            .or_insert(site);
    }
    pub fn control(&mut self, name: String, axes: Vec<String>, start: usize, parent: String) {
        let sites = self.buttons.entry(name).or_insert_with(|| Some(vec![]));
        if let ([axis], Some(Some((end, true)))) = (axes.as_slice(), self.getters.get(&start)) {
            if *end > start && valid_axis(axis) {
                if let Some(s) = sites {
                    s.push(Control {
                        axis: axis.clone(),
                        parent,
                        start,
                        end: *end,
                    });
                }
                return;
            }
        }
        *sites = None;
    }

    pub fn windows(&self, paths: Vec<String>, family: bool, occupied: &Occupied) -> Option<Edits> {
        if paths.is_empty() || (!family && paths.len() != 1) {
            return None;
        }
        let prefix = if family {
            "UMSF50_Publish"
        } else {
            "UMSF49_ArtHandoff"
        };
        let mut edits = Edits::new();
        for path in paths {
            let (start, end) = self.dialogs.get(&path).copied().flatten()?;
            if occupied.contains(&start) || edits.contains_key(&start) {
                return None;
            }
            let key = binding_key(&path, "Dialog");
            edits.insert(start, (end, format!(r#"{prefix}("{key}",{path},"#)));
        }
        Some(edits)
    }

    pub fn buttons(
        &self,
        path: &str,
        axes: Vec<Vec<String>>,
        owner: &str,
        occupied: &Occupied,
    ) -> Option<Edits> {
        let name = shape(path);
        let object = path.strip_suffix("[i0]")?;
        if !valid_axis(object) {
            return None;
        }
        let sites = self.buttons.get(&name)?.as_ref()?;
        if sites.is_empty() || sites.len() != axes.len() {
            return None;
        }
        let mut needed = HashMap::<&str, usize>::new();
        for slot in &axes {
            let [axis] = slot.as_slice() else {
                return None;
            };
            *needed.entry(axis).or_default() += 1;
        }
        let host = shape(owner);
        let mut edits = Edits::new();
        for Control {
            axis,
            parent,
            start,
            end,
        } in sites
        {
            if parent != &host || occupied.contains(start) || edits.contains_key(start) {
                return None;
            }
            let count = needed.get_mut(axis.as_str())?;
            *count = count.checked_sub(1)?;
            let address = indexed(path, "Control", std::slice::from_ref(axis));
            edits.insert(
                *start,
                (*end, format!("UMSF48_Handoff({address},{object}[{axis}],")),
            );
        }
        Some(edits)
    }
}

static DECLARATIONS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| sections(galaxy!("PublicationDeclarations")));
#[derive(Default)]
pub struct Declarations {
    pub displaced: bool,
    pub rectangles: Vec<String>,
    pub grid: bool,
    pub family: bool,
    pub art: bool,
}

impl Declarations {
    fn emit(&self) -> String {
        let mut code = String::new();
        let mut append = |name: &str, helper: &str| {
            code.push_str(&DECLARATIONS[name].replace("@helper", helper));
            code.push('\n');
        };
        if self.displaced {
            append("displaced", "");
        }
        for name in &self.rectangles {
            append("rectangle", name);
        }
        if self.grid {
            append("grid", "");
        }
        if self.family {
            append("family", "");
        }
        if self.art {
            append("art", "");
        }
        code
    }
}

/// Validate both sections before returning either. A replacement spanning
/// the separating newline must never be dropped by two half-open filters.
pub fn render(
    map: &str,
    workers: &str,
    edits: Edits,
    decl: &Declarations,
) -> Result<(String, String), String> {
    render_with_resets(map, workers, edits, decl, BTreeMap::new())
}

pub fn render_with_resets(
    map: &str,
    workers: &str,
    mut edits: Edits,
    decl: &Declarations,
    resets: BTreeMap<usize, String>,
) -> Result<(String, String), String> {
    if edits.is_empty() && resets.is_empty() {
        return Ok((map.into(), workers.into()));
    }
    for (&at, code) in &resets {
        if edits.insert(at, (at, code.clone())).is_some() {
            return Err("Caption retirement overlaps a publication".into());
        }
    }
    let boundary = map.chars().count();
    let mut left = decl.emit();
    let mut right = String::new();
    let mut edits = edits.into_iter().peekable();
    for (offset, source, output, limit) in [
        (0, map, &mut left, boundary),
        (boundary + 1, workers, &mut right, workers.chars().count()),
    ] {
        let mut last = 0;
        let view = ScalarText::new(source);
        while let Some(&(start, _)) = edits.peek() {
            if start >= offset + limit {
                break;
            }
            let (start, (end, prefix)) = edits.next().unwrap();
            let reset = resets.contains_key(&start);
            if start < offset + last || (start >= end && !reset) || end > offset + limit {
                return Err("Invalid displaced control range".into());
            }
            output.push_str(view.slice(last, start - offset));
            output.push_str(&prefix);
            output.push_str(view.slice(start - offset, end - offset));
            if !reset {
                output.push(')');
            }
            last = end - offset;
        }
        output.push_str(view.slice(last, limit));
    }
    if edits.next().is_some() {
        return Err("Invalid displaced control range".into());
    }
    Ok((left, right))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sites_reject_partial_or_competing_claims() {
        let mut sites = Sites::default();
        for i in [3, 20] {
            sites.call(i, i + 2, true);
            sites.control("b[]".into(), vec!["n".into()], i, "host[]".into());
        }
        let claim =
            |reserved| sites.buttons("b[i0]", vec![vec!["n".into()]; 2], "host[i0]", &reserved);
        assert_eq!(claim(Occupied::new()).unwrap().len(), 2);
        assert!(claim(Occupied::from([20])).is_none());
        assert!(sites
            .buttons(
                "b[i0]",
                vec![vec!["n".into()], vec!["m".into()]],
                "host[i0]",
                &Occupied::new()
            )
            .is_none());
    }
    #[test]
    fn caption_resets_share_coordinates_with_publications_without_wrapping_the_next_token() {
        let run = |start| {
            render_with_resets(
                "🌍M",
                "яAB;",
                Edits::from([(4, (6, "log(".into()))]),
                &Declarations::default(),
                BTreeMap::from([(start, "clear();".into())]),
            )
        };
        assert_eq!(run(3).unwrap(), ("🌍M".into(), "clear();яlog(AB);".into()));
        assert_eq!(run(6).unwrap(), ("🌍M".into(), "яlog(AB)clear();;".into()));
        for conflict in [2, 4, 5, 7] {
            assert!(run(conflict).is_err());
        }
    }

    #[test]
    fn map_and_worker_have_separate_unicode_boundaries() {
        let replace = |edits| render("🌍M", "яB", edits, &Declarations::default());
        let edit = |end| (end, "log(".to_string());
        assert_eq!(
            replace(Edits::from([(1, edit(2)), (4, edit(5))])).unwrap(),
            ("🌍log(M)".into(), "яlog(B)".into())
        );
        for (start, end) in [(1, 3), (2, 3), (4, 6), (5, 6), (1, 1)] {
            assert!(replace(Edits::from([(start, edit(end))])).is_err());
        }
    }
}
