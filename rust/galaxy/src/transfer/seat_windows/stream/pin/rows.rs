//! Replaceable rows in a retained window. Each publication uses one
//! parameter for the outer index and a dense set of literal column indices.
//! Preserve aliases, including two stores separated by styling calls.
use super::super::factory::{collect, Shape};
use super::*;
pub(super) struct Row {
    width: usize,
    columns: usize,
    axis: String,
    owner: String,
    kinds: Vec<(String, usize)>,
}
impl Row {
    pub(super) fn signature(&self) -> (usize, usize, &str) {
        (self.width, self.columns, &self.owner)
    }
    pub(super) fn marker(&self, path: &str) -> String {
        format!(
            "UMSO130_Publish(\"{}\",{},DialogControlLastCreated());",
            binding_key(path, "Control"),
            self.axis
        )
    }
    pub(super) fn owner(&self) -> &str {
        &self.owner
    }
    pub(super) fn code(&self, pin: &Pin) -> String {
        let key = binding_key(&pin.field, "Control");
        let mut cases = String::new();
        for (i, (ty, leader)) in self.kinds.iter().enumerate() {
            cases += &format!("        if (i1=={i}) {{ kind={ty}; leader={leader}; }}\n");
        }
        let name = pin.name();
        let body = galaxy!("RenewedRows130")
            .replace("ROW130", &name)
            .replace("KEY130", &key)
            .replace("WIDTH130", &self.width.to_string())
            .replace("COLUMNS130", &self.columns.to_string())
            .replace("CASES130", &cases)
            .replace("OWNER130", &self.owner)
            .replace("USED130", &self.kinds.len().to_string())
            .replace("CELL130", pin.field.trim_end_matches("[i0][i1]"));
        body.trim().into()
    }
}
pub(super) fn discover(
    path: &str,
    stable: &BTreeSet<String>,
    w: Words,
    p: &[usize],
    size: (usize, usize),
    packed: bool,
) -> Option<(Row, usize)> {
    let (width, columns) = size;
    if !(1..=64).contains(&width) || !(2..=128).contains(&columns) {
        return None;
    }
    let base = tokens(path.strip_suffix("[i0][i1]")?).ok()?;
    let custom = collect(w, !packed)?;
    let mut keys = vec![];
    let mut axis = "";
    let mut first = 0;
    let mut owner = String::new();
    let mut last_ctor = None;
    let mut scope = 0;
    let mut prior = 0;
    for at in positions(w, &base) {
        let j = at + base.len();
        if w.get(j) != Some(&"[") || w.get(p[j] + 1) != Some(&"[") {
            return None;
        }
        let second = p[j] + 1;
        let eq = p[second] + 1;
        if !w[eq..].starts_with(&["="])
            || w.get(eq + 1) == Some(&"=")
            || w[eq..].starts_with(&["=", "c_invalidDialogControlId", ";"])
        {
            continue;
        }
        if !w[eq..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"])
            || p[j] != j + 2
            || p[second] != second + 2
            || !ident(w[j + 1])
            || w[second + 1].parse::<usize>().ok()? != keys.len()
            || keys.len() >= columns
        {
            return None;
        }
        if keys.is_empty() {
            axis = w[j + 1];
            first = eq + 4;
            scope = (1..at).rev().find(|&j| {
                w[j] == "{"
                    && p[j] > at
                    && w[j - 1] == ")"
                    && p[j - 1] > 1
                    && w[p[j - 1] - 2] == "void"
            })?;
            if !w[p[scope - 1]..scope]
                .windows(2)
                .any(|s| s == ["int", axis])
            {
                return None;
            }
            prior = scope;
        }
        if axis != w[j + 1]
            || at >= p[scope]
            || w[prior..at].iter().any(|t| {
                matches!(
                    *t,
                    "Wait"
                        | "UMSW_Park"
                        | "DialogControlCreate"
                        | "UMSX_DialogControlCreate"
                        | "DialogControlCreateFromTemplate"
                        | "DialogControlCreateInPanel"
                ) || native(t).starts_with("libNtve_gf_CreateDialogItem")
            })
        {
            return None;
        }
        let mut created = false;
        for i in prior..at {
            if w[i + 1] != "(" {
                continue;
            }
            let Some(shape) = custom.get(w[i]) else {
                continue;
            };
            let (ty, from) = match shape {
                Shape::Panel => ("c_triggerControlTypePanel", i + 2),
                Shape::Typed
                    if matches!(
                        w[i + 2],
                        "c_triggerControlTypeImage" | "c_triggerControlTypeLabel"
                    ) && w[i + 3] == "," =>
                {
                    (w[i + 2], i + 4)
                }
                _ => return None,
            };
            let end = (from..p[i + 1]).find(|&j| w[j] == ",")?;
            let parent = w[from..end].concat();
            if created || !stable.contains(&parent) || !owner.is_empty() && parent != owner {
                return None;
            }
            owner = parent;
            last_ctor = Some((ty.to_owned(), keys.len()));
            created = true;
        }
        keys.push(last_ctor.clone()?);
        prior = eq + 5;
    }
    if keys.len() < 2
        || keys[0].0 != "c_triggerControlTypePanel"
        || keys[1..].iter().any(|k| k.0 == "c_triggerControlTypePanel")
    {
        return None;
    }
    Some((
        Row {
            width,
            columns,
            axis: axis.into(),
            owner,
            kinds: keys,
        },
        first,
    ))
}
