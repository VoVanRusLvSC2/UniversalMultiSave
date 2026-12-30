//! Normalize declared fields once, before any serializer runs. An owned
//! name, an indexed projection and a concrete cell are distinct identities.
use crate::transfer::{registry::layout::declaration, Axes, Names, Routes};
use std::collections::HashMap;

/// Exclude only the current startup handle and the two legacy entry points.
/// A map-owned name sharing their prefix is still part of the checkpoint.
pub fn runtime_trigger(path: &str) -> bool {
    ["gt_UMSStart", "gt_UMSInitialize", "gt_UMS"].contains(&path)
}

#[derive(Default)]
pub struct Declarations {
    pub expanded: bool,
    pub exports: Names,
    pub named: Names,
    pub pins: Routes,
    pub unused: Names,
    pub unused_banks: Names,
    pub other: Option<HashMap<String, (String, Axes)>>,
    pub owners: Routes,
    pub private: Names,
    pub stock: Names,
    pub hints: Routes,
    pub goals: Names,
    pub retire_goals: bool,
}
pub struct Field {
    pub path: String,
    pub kind: String,
    pub axes: Axes,
}
pub struct Decision {
    pub kind: Option<String>,
    pub note: Option<String>,
    pub managed: bool,
    pub widget: Option<Widget>,
}

fn library(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("lib") else {
        return false;
    };
    let word = rest.split(|c: char| !crate::word(c)).next().unwrap();
    word.rfind("_gv_").is_some_and(|i| i > 0)
}

pub fn credential(path: &str, kind: &str) -> bool {
    if kind != "string" {
        return false;
    }
    // Include non-ASCII variants matched by the former case-insensitive
    // prefix and case-folded suffix checks on library credentials.
    let path = path
        .replace(['İ', 'ı'], "i")
        .replace('ſ', "s")
        .to_lowercase()
        .replace('ß', "ss");
    if !library(&path) {
        return false;
    }
    let leaf = declaration(path.rsplit('.').next().unwrap())
        .replace("[]", "")
        .replace('_', "");
    [
        "password",
        "passphrase",
        "privatekey",
        "clientsecret",
        "accesstoken",
        "authtoken",
        "apikey",
    ]
    .iter()
    .any(|ending| leaf.ends_with(ending))
}

fn anonymous(path: &str, named: &Names) -> bool {
    path.split(|c: char| !crate::word(c)).any(|word| {
        let Some((prefix, token)) = word.split_once('_') else {
            return false;
        };
        matches!(prefix, "gt" | "gv" | "lv")
            && token.len() == 16
            && token.bytes().all(|b| b.is_ascii_lowercase())
            && (prefix == "gt" || !named.contains(token))
    })
}

/// The only UI records which can be promoted later are explicit registry
/// candidates. In particular a stock field must never acquire a second ID.
pub enum Widget {
    Image,
    External,
    Guarded(String),
    Builder,
    Isolated(bool),
    Sentinel(String),
    Dormant(String),
    Vacant,
    Registered,
    ScriptLifetime,
    GlobalLifetime,
    Grid,
}

#[derive(Default)]
pub struct Widgets {
    pub external: Routes,
    pub guarded: Routes,
    pub owned: Routes,
    pub scalar: Names,
    pub shells: Names,
    pub images: Names,
    pub art: Names,
    pub builders: Names,
    pub private: Names,
    pub include_names: Names,
    pub sentinel: HashMap<String, Vec<String>>,
    pub dormant: HashMap<String, (String, String)>,
    pub vacant: Routes,
    pub registered: Routes,
    pub script_reset: bool,
    pub global_reset: bool,
}

impl Widgets {
    fn select(
        &self,
        decl: &Declarations,
        path: &str,
        name: &str,
        kind: &str,
        indexed: bool,
    ) -> Option<Widget> {
        if !matches!(kind, "Control" | "Dialog") {
            return None;
        }
        let control = kind == "Control";
        let expanded = decl.expanded;
        let script = decl.exports.contains(path);
        let stock = decl.stock.contains(path);
        let grid = control && indexed && library(path);
        let claim = |state: &Routes| state.get(name).is_some_and(|v| v == kind);
        if script && control && self.images.contains(path) {
            return Some(Widget::Image);
        }
        if expanded {
            if claim(&self.external) {
                return Some(Widget::External);
            }
            if let Some(parent) = self.guarded.get(name) {
                if !parent.is_empty() && (parent != path) == control {
                    return Some(Widget::Guarded(parent.clone()));
                }
            }
            if claim(&self.owned)
                && !self.scalar.contains(name)
                && !self.shells.contains(name)
                && !stock
                && !self.images.contains(path)
                && !grid
            {
                if !control
                    && self.art.contains(path)
                    && self.builders.contains(path)
                    && self.private.contains(path)
                {
                    return Some(Widget::Builder);
                }
                let root = path.split(['.', '[']).next().unwrap();
                return Some(Widget::Isolated(
                    !control || !self.include_names.contains(root),
                ));
            }
            if control && !indexed && !stock {
                if let Some(reads) = self.sentinel.get(path) {
                    return Some(Widget::Sentinel(reads.join(",")));
                }
            }
            if script {
                if let Some((role, owner)) = self.dormant.get(path) {
                    if role == kind {
                        return Some(Widget::Dormant(owner.clone()));
                    }
                }
            }
            if !stock && claim(&self.vacant) {
                return Some(Widget::Vacant);
            }
            if script && !stock && claim(&self.registered) {
                return Some(Widget::Registered);
            }
        }
        if script && !stock && self.script_reset {
            return Some(Widget::ScriptLifetime);
        }
        if !stock && self.global_reset {
            return Some(Widget::GlobalLifetime);
        }
        (expanded && script && grid).then_some(Widget::Grid)
    }
}
impl Declarations {
    /// Resolve explicit exports before generated or unstable display names.
    fn declaration(
        &self,
        path: &str,
        name: &str,
        kind: &str,
        axes: &Axes,
    ) -> (bool, Option<String>) {
        let message = |mode: &str, detail: &str| Some(format!("{mode}\t{kind}\t{path}\t{detail}"));
        if kind == "trigger" && runtime_trigger(path) {
            return (false, None);
        }
        if self.unused.contains(path) && (kind != "revealer" || self.owners.contains_key(name)) {
            return (
                false,
                message(
                    "Unused",
                    "AST declaration only, no parent copies or escapes",
                ),
            );
        }
        if kind == "bank" && self.unused_banks.contains(path.split('[').next().unwrap()) {
            return (
                false,
                message(
                    "Unused",
                    "AST declaration only, no initializer, reads or writes",
                ),
            );
        }
        if credential(path, kind) {
            if self.private.contains(path) {
                if let Some(reason) = self.owners.get(path) {
                    return (false, message("Partial", reason));
                }
            }
            return (
                false,
                message(
                    "Unsupported",
                    "Library credential retained by the live library, excluded from portable banks",
                ),
            );
        }
        if self.exports.contains(path) {
            return (
                true,
                message("ScriptGlobal", "Map-owned Galaxy declaration"),
            );
        }
        if let Some(pin) = self.pins.get(path) {
            let label = if kind == "trigger" {
                "PinnedTrigger"
            } else {
                "PinnedMember"
            };
            let binding = if pin.starts_with("script:") {
                "Map revision"
            } else {
                "GUI ID"
            };
            return (true, message(label, &format!("{binding} {pin}")));
        }
        let stable = match &self.other {
            Some(reference) => reference
                .get(path)
                .is_some_and(|(t, dims)| t == kind && dims == axes),
            None => !anonymous(path, &self.named),
        };
        if !stable {
            return (
                false,
                message("Unstable", "Declaration changed or name is unstable"),
            );
        }
        (true, None)
    }

    pub fn classify(
        &self,
        fields: &[Field],
        widgets: &Widgets,
        manual: Vec<(String, String)>,
    ) -> Result<Vec<Decision>, String> {
        let mut overrides = Routes::new();
        for (path, kind) in &manual {
            let name = declaration(path);
            if let Some(prev) = overrides.insert(name.clone(), kind.clone()) {
                if prev != *kind {
                    return Err(format!("Conflicting integer handles for {name}"));
                }
            }
        }
        let mut result = Vec::with_capacity(fields.len());
        for Field { path, kind, axes } in fields {
            let mut kind = kind.clone();
            let name = declaration(path);
            let (use_field, note) = self.declaration(path, &name, &kind, axes);
            if !use_field {
                result.push(Decision {
                    kind: None,
                    note,
                    managed: false,
                    widget: None,
                });
                continue;
            }
            if kind == "int" {
                if let Some(selected) = overrides.remove(&name) {
                    kind = selected;
                } else if self.stock.contains(path) {
                    kind = "Control".into();
                } else if let Some(hint) = self.hints.get(&name) {
                    kind = hint.clone();
                }
            }
            let managed = self.expanded
                && kind == "Objective"
                && self.goals.contains(&name)
                && !self.retire_goals;
            let widget = widgets.select(self, path, &name, &kind, !axes.is_empty());
            result.push(Decision {
                kind: Some(kind),
                note,
                managed,
                widget,
            });
        }
        if let Some((path, _)) = manual
            .iter()
            .find(|(path, _)| overrides.contains_key(&declaration(path)))
        {
            return Err(format!("Unknown integer handle: {path}"));
        }
        Ok(result)
    }
}

impl Widget {
    pub fn report(&self, path: &str, kind: &str) -> Vec<String> {
        let partial = |details: &str| vec![format!("Partial\t{kind}\t{path}\t{details}")];
        match self{
            Self::Image=>vec![format!("ImageRebind\tControl\t{path}\tRecreate literal image on surviving dialog")],
            Self::External=>partial("External UI until global reset. No recreation after lifetime ends"),
            Self::Guarded(parent)=>partial(&format!("Live UI only. Skip retired parent {parent}")),
            Self::Builder|Self::Registered=>vec![],
            Self::Isolated(_) if kind=="Dialog"=>vec![],
            Self::Isolated(_)=>partial("AST isolated UI lifetime, live properties only"),
            Self::Sentinel(reads)=>vec![
                format!("Supported\tControl\t{path}\tEmpty handle. No reachable constructor. Value checked after load."),
                format!("EmptyControl50\tControl\t{path}\t{reads}"),
            ],
            Self::Dormant(wrapper)=>vec![format!("DefaultOnly\t{kind}\t{path}\tAST uncalled library action {wrapper}, verify sentinel")],
            Self::Vacant=>vec![format!("Supported\t{kind}\t{path}\tAST default only. No constructor, escape or other write.")],
            Self::ScriptLifetime=>vec![format!("Unsupported\t{kind}\t{path}\tUntracked script UI lifetime")],
            Self::GlobalLifetime=>vec![format!("Unsupported\t{kind}\t{path}\tUnsafeLifetime: the map destroys UI handles")],
            Self::Grid=>partial("Placement, size, flags, live inputs, fades and recorded properties on live library controls"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Field {
        Field {
            path: "hud[i0].button".into(),
            kind: "int".into(),
            axes: vec![("i0".into(), "9".into())],
        }
    }
    #[test]
    fn overrides_are_declaration_scoped_and_must_not_conflict() {
        let decl = Declarations {
            expanded: true,
            ..Default::default()
        };
        let widgets = Widgets {
            registered: Routes::from([("hud[].button".into(), "Control".into())]),
            ..Default::default()
        };
        let mut handles = vec![("hud[i].button".into(), "Control".into())];
        let result = decl
            .classify(&[field()], &widgets, handles.clone())
            .unwrap();
        assert_eq!(result[0].kind.as_deref(), Some("Control"));
        assert!(result[0].widget.is_none());
        handles.push(("hud[1].button".into(), "Dialog".into()));
        assert!(decl.classify(&[field()], &widgets, handles).is_err());
    }
    #[test]
    fn ownership_requires_same_member_path_and_role() {
        let mut decl = Declarations {
            expanded: true,
            ..Default::default()
        };
        let name = "hud[].button";
        decl.hints.insert(name.into(), "Control".into());
        decl.exports.insert(field().path);
        let mut widgets = Widgets::default();
        widgets.registered.insert(name.into(), "Control".into());
        let classify = |w: &Widgets| {
            decl.classify(&[field()], w, vec![])
                .unwrap()
                .pop()
                .unwrap()
                .widget
        };
        assert!(matches!(classify(&widgets), Some(Widget::Registered)));
        widgets.external.insert(name.into(), "Control".into());
        assert!(matches!(classify(&widgets), Some(Widget::External)));
        widgets.external.clear();
        widgets.registered.insert(name.into(), "Dialog".into());
        assert!(classify(&widgets).is_none());
    }
    #[test]
    fn credential_and_anonymous_names_are_not_portable_by_default() {
        assert!(credential(
            "libExample_gv_cfg[i0].lv_Access_token",
            "string"
        ));
        assert!(!credential("libX_gv_tokenHint", "string"));
        let known = Names::from(["abcdefghijklmnop".into()]);
        assert!(!anonymous("gv_abcdefghijklmnop", &known));
        assert!(anonymous("gt_abcdefghijklmnop", &known));
        assert!(anonymous("gv_test[i0].lv_abcdefghijklmnop", &Names::new()));
    }
}
