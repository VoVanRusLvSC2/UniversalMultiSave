//! A name assigned by several factories is a reference into an allocation
//! sequence. The anonymous entry carries its own state. Never create an
//! extra copy for a name, even if a different factory produced it on load.
use super::{
    binding_key, once, paired_delimiters, positions, tokens, BTreeMap, BTreeSet, Stream, Words,
};
use crate::frames::panel_children::grids::suspended::Window;
const TAG: &str = "DrawReference125\tControl\t";
pub const RUNTIME: &str = galaxy!("DrawReference125");
pub struct Link {
    pub path: String,
    owners: BTreeMap<String, usize>,
    borrowed: Option<(String, String)>,
}
pub fn routed(rows: &[String], f: &str) -> bool {
    rows.iter().any(|r| r.starts_with(&format!("{TAG}{f}\t")))
}
impl Link {
    pub fn draws(&self, parent: &str) -> bool {
        self.owners.contains_key(parent)
    }
    pub fn discover(
        src: Words,
        streams: &[Stream],
        candidates: &BTreeSet<String>,
        windows: &[Window],
    ) -> Result<BTreeMap<String, Self>, String> {
        let mut out = BTreeMap::new();
        let pairs = paired_delimiters(src)?;
        for path in candidates {
            let array = path.ends_with("[i0]");
            let stem = path.strip_suffix("[i0]").unwrap_or(path);
            if stem.contains('[') {
                continue;
            }
            let base = tokens(stem)?;
            let suspended = windows.iter().find(|w| w.fields().any(|f| f == path));
            if suspended.is_some_and(|s| s.exclusive(path) || array) {
                continue;
            }
            let mut owners = BTreeMap::new();
            let mut foreign = 0;
            let mut invalid = false;
            for at in positions(src, &base) {
                let mut end = at + base.len();
                if array && src.get(end) == Some(&"[") {
                    end = pairs[end] + 1;
                }
                if src.get(end) != Some(&"=") || src.get(end + 1) == Some(&"=") {
                    continue;
                }
                if src[end..].starts_with(&["=", "c_invalidDialogControlId", ";"]) {
                    continue;
                }
                if !src[end..].starts_with(&["=", "DialogControlLastCreated", "(", ")", ";"]) {
                    invalid = true;
                    break;
                }
                if let Some(s) = streams.iter().find(|s| s.writes.contains_key(&end)) {
                    if s.members.contains_key(path) {
                        invalid = true;
                        break;
                    }
                    owners.insert(s.owner.clone(), s.width);
                } else {
                    foreign += 1;
                }
            }
            if invalid || owners.is_empty() || foreign != usize::from(suspended.is_some()) {
                continue;
            }
            let borrowed =
                suspended.map(|w| (w.external(path, path, true), w.external(path, path, false)));
            out.insert(
                path.clone(),
                Self {
                    path: path.clone(),
                    owners,
                    borrowed,
                },
            );
        }
        Ok(out)
    }
    fn name(&self) -> String {
        format!("UMSO125_Ref{}", binding_key(&self.path, "Control"))
    }
    pub fn note(&self) -> String {
        format!(
            "{TAG}{}\t{}",
            self.path,
            serde_json::to_string(&self.owners).unwrap()
        )
    }
    pub fn verdict(&self) -> String {
        format!("Supported\tControl\t{}\tObserved child reference. Checked owner, ordinal, vacancy and shared identity.",self.path)
    }
    pub fn call(&self, phase: u8) -> String {
        let failure = if matches!(phase, 1 | 3) {
            "return false;"
        } else {
            "return;"
        };
        let axis = if self.path.contains("[i0]") {
            "i0"
        } else {
            "0"
        };
        format!("if (!{}(k,{axis},{phase})) {{ {failure} }}", self.name())
    }
    pub fn code(&self) -> String {
        let name = self.name();
        let field = &self.path;
        let mut cases = String::new();
        let mut offset = 1;
        for (parent, width) in &self.owners {
            let key = binding_key(parent, "Dialog");
            for i in 0..*width {
                let variable = parent.replace("[i0]", &format!("[{i}]"));
                let addr = if variable == *parent {
                    key.clone()
                } else {
                    format!("{key}_{i}")
                };
                cases+=&format!("if ((phase==0 && actual>0 && actual=={variable}) || (phase!=0 && route=={offset})) {{ route={offset}; owner={variable}; panel=\"{addr}\"; }}\n    ");
                offset += 1;
            }
        }
        let guard = self
            .borrowed
            .as_ref()
            .map(|(now, saved)| {
                format!("if (phase==0) {{ borrowed={now}; }} else {{ borrowed={saved}; }}")
            })
            .unwrap_or_default();
        format!(
            r#"bool {name}(string key,int i0,int phase) {{
    int route=0;
    int actual=0;
    int owner=0;
    int value;
    bool borrowed=false;
    string panel="";
    {guard}
    if (phase==0) {{
        if (!borrowed && {field}>0) {{ actual=DialogControlGetDialog({field}); }}
    }}
    else {{ route=UMS_LoadInt(key+"Route125")-1; }}
    {cases}
    value=UMSO125_Resolve(key,phase,{field},route,panel,owner,borrowed);
    if (value<0) {{ return false; }}
    if (phase==2 && !borrowed) {{
        if (value==0) {{ {field}=c_invalidDialogControlId; }}
        else {{ {field}=value; }}
    }}
    return true;
}}"#
        )
    }
}
pub(super) fn verify(w: Words, rows: &[String]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for row in rows.iter().filter_map(|s| s.strip_prefix(TAG)) {
        let (f, encoded) = row.split_once('\t').ok_or("Malformed draw reference")?;
        let owners: BTreeMap<String, usize> =
            serde_json::from_str(encoded).map_err(|e| e.to_string())?;
        if !names.insert(f)
            || owners.is_empty()
            || owners.iter().any(|(p, n)| {
                !(1..=64).contains(n)
                    || !rows
                        .iter()
                        .any(|r| r.starts_with(&format!("{}{p}\t{n}\t", super::TAG)))
            })
        {
            return Err("Lost reference owner".into());
        }
        let mut borrowed = None;
        for line in rows.iter().filter(|l| l.starts_with("SuspendedWindow97\t")) {
            let window = Window::parse(line).ok_or("Malformed reference window")?;
            if window.fields().any(|p| p == f) {
                if window.exclusive(f) || borrowed.is_some() {
                    return Err("Conflicting draw references".into());
                }
                borrowed = Some((window.external(f, f, true), window.external(f, f, false)));
            }
        }
        let link = Link {
            path: f.into(),
            owners,
            borrowed,
        };
        if !rows.contains(&link.verdict()) {
            return Err("Missing reference approval".into());
        }
        once(w, &link.code())?;
        for phase in 0..4 {
            once(w, &link.call(phase))?;
        }
    }
    if !names.is_empty() {
        once(w, RUNTIME)?;
    }
    if w.iter().filter(|v| v.starts_with("UMSO125_Ref")).count() != names.len() * 5 {
        return Err("Invalid reference inventory".into());
    }
    Ok(())
}
