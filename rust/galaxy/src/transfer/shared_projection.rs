//! Synthesize constructor, seat membership and UI evidence together. All
//! proofs refer to one Recovery descriptor and one declared parent slot.
use super::{
    shared_factory::{emit, Constructor, Parent, Recipe},
    shared_retirement::{reserved, Effects},
    shared_routes::{Evidence, Routes},
};
use crate::keys::binding_key;

pub struct Descriptor {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub parent: String,
    pub parent_path: String,
    pub constructor: String,
    pub width: usize,
    pub derived: bool,
    pub single: bool,
    pub host: Option<(String, String)>,
    pub before: Vec<Vec<String>>,
    pub caption: bool,
    pub style: bool,
    pub known: bool,
    pub parent_known: bool,
    pub parent_window: bool,
    pub excluded: bool,
    pub data: Evidence,
    pub scalar: Option<Effects>,
    pub broadcast: bool,
}

#[derive(Default)]
pub struct Claims {
    pub notes: Vec<String>,
    pub roles: Vec<Role>,
    pub artwork: Option<&'static str>,
}
pub enum Role {
    Window,
    Owner,
    Edit,
    SeatCaption,
    NativeLabel,
    Label,
    Check,
    RawButton,
    Button,
    Broadcast,
}
use Role::*;
impl Claims {
    fn add(&mut self, role: Role, tag: &str, detail: &str) {
        self.roles.push(role);
        self.notes.push(format!("{tag}\tControl\t{detail}"));
    }
}
impl Descriptor {
    fn window(&self, routes: &Routes) -> bool {
        self.constructor == "DialogCreate"
            && self.host.is_none()
            && self.known
            && !self.excluded
            && !reserved(&self.name)
            && routes.allows(&self.data.effects, &["DialogSetVisible", "DialogIsVisible"])
            && self.data.setters.iter().all(|(m, _)| {
                matches!(
                    m.as_str(),
                    "DialogSetVisible" | "DialogSetImageVisible" | "DialogSetFullscreen"
                )
            })
    }
    fn scalar_art(&self) -> Option<&'static str> {
        let facts = self.scalar.as_ref()?;
        if !self.single
            || self.parent != self.parent_path
            || !self.before.is_empty()
            || !self.data.setters.is_empty()
            || facts.read
            || facts.opaque
            || facts.makers.as_slice() != [self.constructor.as_str()]
        {
            return None;
        }
        match self.constructor.as_str() {
            "libNtve_gf_CreateDialogItemLabel"
                if self.caption
                    && facts.writes.len() == 1
                    && facts.writes.contains("libNtve_gf_SetDialogItemText") =>
            {
                Some("Label")
            }
            "libNtve_gf_CreateDialogItemImage" if facts.writes.is_empty() => Some("Image"),
            _ => None,
        }
    }
    fn child(&self, routes: &Routes, claims: &mut Claims, detail: &str) {
        if !self.known || !self.before.is_empty() {
            return;
        }
        let data = &self.data;
        let positioned = data.setters.len() == 2
            && data.methods(&["DialogControlSetPosition", "DialogControlSetSize"], &[])
            && data.setters.iter().all(|(_, args)| {
                args.first()
                    .is_some_and(|group| group == "PlayerGroupAll()")
            });
        let array = self.path.ends_with("[i0]");
        let fixed = array
            && self.parent_known
            && routes.startup
            && routes.allows(
                &data.effects,
                &["DialogControlSetVisible", "DialogControlSetEnabled"],
            )
            && routes.allows(&data.parent, &["DialogIsVisible", "DialogSetVisible"]);
        // Only a native edit box with explicit placement permits live string
        // readback. A keyboard edit need not have an observable setter.
        if fixed && data.raw && data.args == ["c_triggerControlTypeEditBox"] && positioned {
            claims.add(Edit, "SharedEdit49", detail);
        }
        let label = data.raw && data.args == ["c_triggerControlTypeLabel"];
        if label
            && self.style
            && self.parent_window
            && array
            && positioned
            && routes.allows(
                &data.effects,
                &[
                    "libNtve_gf_SetDialogItemText",
                    "DialogControlSetVisible",
                    "DialogControlSetEnabled",
                ],
            )
        {
            claims.add(SeatCaption, "SharedSeatCaption50", detail);
        }
        if !self.parent_known {
            return;
        }
        if fixed
            && self.constructor == "libNtve_gf_CreateDialogItemLabel"
            && data.setters.is_empty()
        {
            claims.add(NativeLabel, "SharedNativeLabel49", detail);
        }
        if label && routes.label(data) {
            claims.add(Label, "SharedLabel49", detail);
        }
        if data.raw && data.args == ["c_triggerControlTypeCheckBox"] {
            if let Some((callback, handle)) = routes.checkbox(&self.name, data) {
                claims.add(
                    Check,
                    "SharedCheck49",
                    &format!("{detail}\t{callback}\t{handle}"),
                );
            }
        }
        if data.raw || self.constructor == "libNtve_gf_CreateDialogItemButton" {
            if let Some((callback, handle)) = routes.button(&self.name, data) {
                if data.raw {
                    claims.add(RawButton, "SharedRawButton49", detail);
                }
                claims.add(
                    Button,
                    "SharedButton49",
                    &format!("{detail}\t{callback}\t{handle}"),
                );
            }
        }
    }
    fn claim(&self, routes: &Routes, recipe: &mut Recipe) -> Claims {
        let mut claims = Claims::default();
        let path = &self.path;
        if self.parent.is_empty() {
            if self.window(routes) {
                claims.roles.push(Window);
                claims
                    .notes
                    .push(format!("SharedWindow49\tDialog\t{path}\t{}", self.width));
            }
            return claims;
        }
        let detail = format!("{path}\t{}", self.parent_path);
        if !self.derived {
            self.child(routes, &mut claims, &detail);
            if let Some(kind) = self.scalar_art() {
                claims.artwork = Some(kind);
                claims
                    .notes
                    .push(format!("SharedArtwork49\tControl\t{detail}\t{kind}"));
            }
            claims.add(Owner, "SharedOwnerCheck", &detail);
        }
        if self.broadcast
            && self.known
            && !self.parent_known
            && self.before.is_empty()
            && (self.parent_path == self.parent || self.derived)
            && path.ends_with("[i0]")
            && recipe.function == "UMSX_libNtve_gf_CreateDialogItemButton"
        {
            if let Some((callback, handle)) = routes.button(&self.name, &self.data) {
                let parent = binding_key(&self.parent_path, "Dialog");
                if self.derived {
                    recipe.body += &galaxy!("SharedUIOwner")
                        .replace("@key", &binding_key(path, &self.kind))
                        .replace("@count", "1")
                        .replace("@handle", &format!("UMSF47_Probe{parent}()"));
                    claims.add(Owner, "SharedOwnerCheck", &detail);
                }
                recipe.guard += &format!(" || (mask==0 && UMS_LoadInt(\"{parent}Slots47\")>1)");
                claims.add(Broadcast, "BroadcastButton50", &detail);
                claims.add(
                    Button,
                    "SharedButton49",
                    &format!("{detail}\t{callback}\t{handle}"),
                );
            }
        }
        claims
    }
    pub fn plan(self, routes: &Routes) -> (Recipe, Claims) {
        let ctor = Constructor {
            name: self.constructor.clone(),
            args: self.data.args.clone(),
            setters: self.data.setters.clone(),
        };
        let parent = (!self.parent.is_empty()).then_some(Parent::Seats {
            path: &self.parent_path,
            width: self.width,
            derived: self.derived,
        });
        let mut recipe = emit(&self.path, &self.kind, ctor, parent);
        let mut claims = self.claim(routes, &mut recipe);
        let path = &self.path;
        let key = binding_key(path, &self.kind);
        if self.caption {
            recipe.body += &galaxy!("SharedUICaption").replace("@key", &key);
            recipe.guard += &format!(" || (mask>0 && !UMSF47_Caption{key}())");
            claims
                .notes
                .push(format!("SharedCaption\tControl\t{path}\tPer-seat journal"));
        }
        if !self.before.is_empty() {
            let labels: String = self
                .before
                .iter()
                .map(|args| galaxy!("SharedUILabel").replace("@args", &args.join(",")))
                .collect();
            recipe.body += &galaxy!("SharedUILabels")
                .replace("@key", &key)
                .replace("@labels", labels.trim_end());
            claims.notes.push(format!(
                "SharedLabels\tControl\t{path}\t{}",
                self.before.len()
            ));
        }
        if let Some((mut probe, guard)) = self.host {
            probe += &recipe.body;
            recipe.body = probe;
            recipe.guard = guard;
        }
        let parent = if self.parent.is_empty() {
            "-"
        } else {
            &self.parent
        };
        claims.notes.push(format!(
            "SharedFactory\t{}\t{path}\t{parent}\t{}",
            self.kind, recipe.function
        ));
        (recipe, claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edit() -> Descriptor {
        Descriptor {
            name: "edit".into(),
            path: "edit[i0]".into(),
            kind: "Control".into(),
            parent: "p".into(),
            parent_path: "p[i0]".into(),
            constructor: "DialogControlCreate".into(),
            width: 8,
            derived: false,
            single: false,
            host: None,
            before: vec![],
            caption: false,
            style: false,
            known: true,
            parent_known: true,
            parent_window: true,
            excluded: false,
            scalar: None,
            broadcast: false,
            data: Evidence {
                raw: true,
                args: vec!["c_triggerControlTypeEditBox".into()],
                setters: ["DialogControlSetPosition", "DialogControlSetSize"]
                    .iter()
                    .map(|m| {
                        (
                            m.to_string(),
                            vec!["PlayerGroupAll()".into(), "0".into(), "0".into()],
                        )
                    })
                    .collect(),
                effects: vec!["initialize".into()],
                parent: vec!["DialogIsVisible".into()],
            },
        }
    }
    #[test]
    fn decline_edit_when_the_group_or_constructor_is_uncertain() {
        let routes = Routes::new(true, vec![]);
        let accepts =
            |item: Descriptor| item.plan(&routes).1.roles.iter().any(|r| matches!(r, Edit));
        assert!(accepts(edit()));
        let mut partial = edit();
        partial.data.setters[0].1[0] = "PlayerGroupSingle(2)".into();
        assert!(!accepts(partial));
        let mut opaque = edit();
        opaque.parent_known = false;
        assert!(!accepts(opaque));
        let mut before = edit();
        before.before.push(vec!["1".into()]);
        assert!(!accepts(before));
    }
}
