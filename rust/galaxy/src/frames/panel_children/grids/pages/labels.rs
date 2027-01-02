//! Two publications of the same scalar do not imply that the earlier
//! label was removed. Prove the second factory and retain both controls.
use super::*;

pub(super) const FORWARD: &str = "void UMSW107_Publish(string key,int owner,int child);";
pub const RUNTIME: &str = galaxy!("SharedLabel107");

fn publication(
    p: &Program<'_>,
    field: &str,
    root: &str,
    builders: &BTreeSet<String>,
    packed: bool,
) -> Option<(String, usize)> {
    let w = p.w;
    let mut other = None;
    let mut page = false;
    for at in positions(w, &[field, "=", "DialogControlLastCreated", "(", ")", ";"]) {
        let start = p.pairs[at.checked_sub(2)?].checked_sub(1)?;
        if bare(w[start]) != "libNtve_gf_CreateDialogItemLabel"
            || call_end(p, start)? + 1 != at
            || !matches!(w[start.checked_sub(1)?], ";" | "{" | "}")
        {
            return None;
        }
        let owner = w[start + 2];
        if owner == root && w.get(start + 3) == Some(&"[") {
            if page {
                return None;
            }
            page = true;
            continue;
        }
        if !identifier(owner) || w[start + 3] != "," || !builders.contains(owner) || other.is_some()
        {
            return None;
        }
        let mut next = at + 6;
        if packed && w.get(next) == Some(&"UMSO123_Add") {
            // The alternate window can also own an ordered draw stream.
            // Its marker observes the same label before the page alias.
            let record = format!(
                "UMSO123_Add({owner},DialogControlLastCreated(),c_triggerControlTypeLabel);"
            );
            let draw = tokens(&record).ok()?;
            if !w[next..].starts_with(&draw) {
                return None;
            }
            next += draw.len();
        }
        other = Some((owner, next));
    }
    let (parent, at) = other?;
    if !page {
        return None;
    }
    factory::site(p, parent, packed)?;
    Some((parent.to_owned(), at))
}

impl Pages {
    pub(super) fn labels(
        &mut self,
        p: &Program<'_>,
        builders: &BTreeSet<String>,
        packed: bool,
        marks: &mut source::Edits,
    ) {
        let Some(root) = self.window.strip_suffix("[i0]") else {
            return;
        };
        for (f, role) in &self.roles {
            if *role != 'F' {
                continue;
            }
            if let Some((parent, at)) = publication(p, f, root, builders, packed) {
                let key = binding_key(f, "Control");
                marks.push((at, format!("UMSW107_Publish(\"{key}\",{parent},{f});")));
                self.alternates.insert(f.clone(), parent);
            }
        }
    }
    pub fn has_labels(&self) -> bool {
        !self.alternates.is_empty()
    }
    pub fn dual(&self, path: &str) -> bool {
        self.alternates.contains_key(path)
    }
    pub fn label_call(&self, path: &str, phase: u8) -> String {
        let (page, site) = self.location(path);
        let id = self.page(page);
        let other = &self.alternates[path];
        let key = self.key();
        let other_key = binding_key(other, "Dialog");
        if phase == 3 {
            return format!("{path}=UMSF107_Restore(k,{id},{site},{other}); if (DataTableGetString(true,\"UMS.VerifyError\")!=\"\") {{ return; }} UMS_RegisterControl(k,{path});");
        }
        let exit = if phase == 0 {
            "return;"
        } else {
            "return false;"
        };
        format!("if (!UMSF107_Label(k,{path},{id},{site},\"{key}_{page}\",{other},\"{other_key}\",{phase})) {{ {exit} }}")
    }
}
