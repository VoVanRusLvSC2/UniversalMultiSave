//! Match shared controls to their Recovery event evidence. Recreating a
//! control changes its handle. Only a wildcard subscription with a proven
//! EventDialogControl() == field[EventPlayer()] comparison survives this.
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Registration {
    pub owner: i64,
    pub handle: Option<String>,
    pub callback: Option<String>,
    pub name: String,
    pub args: Vec<String>,
}

type Comparison = (String, String, String, String);
#[derive(Default)]
pub struct Routes {
    pub startup: bool,
    comparisons: HashMap<String, Option<Comparison>>,
    aliases: HashMap<(String, String), Option<String>>,
    callbacks: HashMap<String, Option<String>>,
    creators: HashMap<String, Option<(String, i64)>>,
    events: HashMap<String, Vec<Registration>>,
}

fn unique<K: Eq + std::hash::Hash, T>(map: &mut HashMap<K, Option<T>>, key: K, value: T) {
    // Duplicate witnesses, including identical source statements, are ambiguous.
    map.entry(key)
        .and_modify(|v| *v = None)
        .or_insert(Some(value));
}

const ENABLE: &str = "DialogControlSetEnabled";
const VISIBLE: &str = "DialogControlSetVisible";
const CHECK: &str = "libNtve_gf_SetDialogItemChecked";
const STYLE: &str = "libNtve_gf_SetDialogItemStyle";
const TEXT: &str = "libNtve_gf_SetDialogItemText";
const TOOLTIP: &str = "libNtve_gf_SetDialogItemTooltip";
const TINT: &str = "libNtve_gf_SetDialogItemColor";
const POSITION: &str = "DialogControlSetPosition";
const SIZE: &str = "DialogControlSetSize";
const ROUTE: &str = "checkedRoute";
const SHOW: &str = "DialogSetVisible";
pub type Setters = Vec<(String, Vec<String>)>;
pub type Listener = (String, String);

pub struct Evidence {
    pub raw: bool,
    pub args: Vec<String>,
    pub setters: Setters,
    pub effects: Vec<String>,
    pub parent: Vec<String>,
}

impl Evidence {
    pub(super) fn methods(&self, required: &[&str], optional: &[&str]) -> bool {
        required
            .iter()
            .all(|&m| self.setters.iter().any(|(s, _)| s == m))
            && self
                .setters
                .iter()
                .all(|(m, _)| required.contains(&m.as_str()) || optional.contains(&m.as_str()))
    }

    fn raw_button(&self) -> bool {
        // Native buttons have no library defaults. Geometry and text must
        // each be set once and explicitly target the whole player group.
        self.args == ["c_triggerControlTypeButton"]
            && self.setters.len() == 3
            && self.methods(&[TEXT, POSITION, SIZE], &[])
            && self.setters.iter().all(|(m, args)| {
                let group = if m == TEXT { args.last() } else { args.first() };
                group.is_some_and(|g| g == "PlayerGroupAll()")
            })
    }
}

impl Routes {
    pub fn new(startup: bool, checks: Vec<(String, String)>) -> Self {
        let mut routes = Self {
            startup,
            ..Default::default()
        };
        for (field, callback) in checks {
            unique(&mut routes.callbacks, field, callback);
        }
        routes
    }

    pub fn add(&mut self, r: Registration) {
        let handle = r.handle.clone().unwrap_or_default();
        if r.name == "TriggerCreate" {
            if let Some(callback) = r.callback.as_ref() {
                unique(
                    &mut self.creators,
                    callback.clone(),
                    (handle.clone(), r.owner),
                );
            }
        }
        if !handle.is_empty() {
            self.events.entry(handle).or_default().push(r);
        }
    }

    fn listener(&self, field: &str, event: &str) -> Option<Listener> {
        let callback = self.callbacks.get(field)?.as_ref()?;
        let (handle, owner) = self.creators.get(callback)?.as_ref()?;
        let entries = self.events.get(handle)?;
        if *owner < 0 || entries.len() != 2 {
            return None;
        }
        let r = entries
            .iter()
            .find(|r| r.name == "TriggerAddEventDialogControl")?;
        if r.owner != *owner
            || r.args
                != [
                    handle.as_str(),
                    "c_playerAny",
                    "c_invalidDialogControlId",
                    event,
                ]
        {
            return None;
        }
        Some((callback.clone(), handle.clone()))
    }

    pub(super) fn allows(&self, uses: &[String], allowed: &[&str]) -> bool {
        uses.iter()
            .all(|m| (self.startup && m == "initialize") || allowed.contains(&m.as_str()))
    }

    pub fn label(&self, e: &Evidence) -> bool {
        self.allows(&e.parent, &[SHOW])
            && self.allows(&e.effects, &[TINT, TEXT, VISIBLE, ENABLE])
            && e.methods(
                &[STYLE, TINT, TEXT, POSITION, SIZE],
                &[TOOLTIP, ENABLE, VISIBLE],
            )
    }

    pub fn checkbox(&self, field: &str, e: &Evidence) -> Option<Listener> {
        if self.allows(&e.parent, &[SHOW])
            && self.allows(&e.effects, &[ROUTE, ENABLE, VISIBLE, CHECK])
            && e.setters.len() == 2
            && e.methods(&[POSITION, SIZE], &[])
        {
            return self.listener(field, "c_triggerControlEventTypeChecked");
        }
        None
    }

    pub fn button(&self, field: &str, e: &Evidence) -> Option<Listener> {
        if !self.allows(&e.parent, &[SHOW, "DialogIsVisible"])
            || !self.allows(&e.effects, &[VISIBLE, ENABLE, TEXT, TOOLTIP, ROUTE])
        {
            return None;
        }
        let complete = if e.raw {
            e.raw_button()
        } else {
            e.methods(&[], &[VISIBLE, ENABLE, TEXT, TOOLTIP])
        };
        if !complete {
            return None;
        }
        if !e.effects.iter().any(|m| m == ROUTE) {
            return Some(("-".into(), "-".into()));
        }
        self.listener(field, "c_triggerControlEventTypeClick")
    }
}

impl Routes {
    pub fn attached(&self, field: &str, uses: &[String]) -> Option<(String, String, String)> {
        if !self.startup
            || !self.allows(
                uses,
                &[
                    VISIBLE,
                    ENABLE,
                    "DialogControlFadeTransparency",
                    TEXT,
                    TOOLTIP,
                    ROUTE,
                    "comparison",
                ],
            )
            || !uses.iter().any(|m| m == ROUTE)
        {
            return None;
        }
        let (callback, handle) = self.listener(field, "c_triggerControlEventTypeClick")?;
        let local = match self.comparisons.get(field) {
            None if !uses.iter().any(|m| m == "comparison") => String::new(),
            Some(Some((function, local, op, seat)))
                if function == &callback && op == "==" && seat == "EventPlayer()" =>
            {
                let key = (callback.clone(), format!("{field}[EventPlayer()]"));
                if self.aliases.get(&key)?.as_ref()? != local {
                    return None;
                }
                local.clone()
            }
            _ => return None,
        };
        Some((callback, handle, local))
    }

    pub fn compare(&mut self, field: String, test: Comparison) {
        unique(&mut self.comparisons, field, test);
    }

    pub fn alias(&mut self, owner: String, reference: String, local: String) {
        unique(&mut self.aliases, (owner, reference), local);
    }
}

impl Evidence {
    /// Rows must be reconstructible in constructor order. A literal selection
    /// must refer to an item already created at that point.
    pub fn list(&self) -> Option<(String, usize)> {
        let [kind] = self.args.as_slice() else {
            return None;
        };
        if !self.raw
            || !matches!(
                kind.as_str(),
                "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
            )
            || !self.effects.iter().all(|m| {
                matches!(
                    m.as_str(),
                    "DialogControlGetSelectedItem"
                        | "DialogControlSelectItem"
                        | VISIBLE
                        | ENABLE
                        | "initialize"
                )
            })
        {
            return None;
        }
        let (mut rows, mut size, mut position) = (0, 0, 0);
        for (m, args) in &self.setters {
            if args.first()?.as_str() != "PlayerGroupAll()" {
                return None;
            }
            match m.as_str() {
                "DialogControlAddItem" => rows += 1,
                "DialogControlSelectItem" => {
                    let index = args.get(1)?;
                    if !index.bytes().all(|c| c.is_ascii_digit())
                        || !(1..=rows).contains(&index.parse().ok()?)
                    {
                        return None;
                    }
                }
                SIZE => size += 1,
                POSITION => position += 1,
                _ => return None,
            }
        }
        (rows > 0 && size == 1 && position == 1).then(|| (kind.clone(), rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click() -> (Routes, Evidence, Registration) {
        let mut table = Routes::new(true, vec![("box".into(), "callback".into())]);
        let create = Registration {
            owner: 4,
            handle: Some("trigger".into()),
            callback: Some("callback".into()),
            name: "TriggerCreate".into(),
            args: vec![],
        };
        let register = Registration {
            owner: 4,
            handle: create.handle.clone(),
            callback: None,
            name: "TriggerAddEventDialogControl".into(),
            args: [
                "trigger",
                "c_playerAny",
                "c_invalidDialogControlId",
                "c_triggerControlEventTypeClick",
            ]
            .map(String::from)
            .to_vec(),
        };
        table.add(create);
        let e = Evidence {
            raw: true,
            args: vec!["c_triggerControlTypeButton".into()],
            setters: [SIZE, POSITION, TEXT]
                .into_iter()
                .map(|m| (m.into(), vec!["PlayerGroupAll()".into()]))
                .collect(),
            effects: vec![ROUTE.into()],
            parent: vec!["initialize".into()],
        };
        (table, e, register)
    }

    #[test]
    fn ambiguous_callbacks_and_double_registration_are_excluded() {
        let (mut t, e, r) = click();
        t.add(r.clone());
        assert_eq!(
            t.button("box", &e),
            Some(("callback".into(), "trigger".into()))
        );
        t.add(r);
        assert!(t.button("box", &e).is_none());
        let (mut t, e, r) = click();
        let create = t.events["trigger"][0].clone();
        t.add(create);
        t.add(r);
        assert!(t.button("box", &e).is_none());
    }

    #[test]
    fn checks_event_scope_and_all_player_defaults() {
        for n in 0..7 {
            let (mut t, mut e, mut r) = click();
            match n {
                0 => r.owner = 9,
                1 => r.args[1] = "0".into(),
                2 => r.args[2] = "box[1]".into(),
                3 => r.args[3] = "c_triggerControlEventTypeChecked".into(),
                4 => e.setters[0].1.clear(),
                5 => e.setters[2].1.push("PlayerGroupSingle(2)".into()),
                _ => e.effects.push("unknownCall".into()),
            }
            t.add(r);
            assert!(t.button("box", &e).is_none());
        }
    }

    #[test]
    fn attachment_checks_unique_local_in_the_same_callback() {
        let (mut t, e, r) = click();
        t.add(r);
        assert!(t.attached("box", &e.effects).is_some());
        t.compare(
            "box".into(),
            (
                "callback".into(),
                "id".into(),
                "==".into(),
                "EventPlayer()".into(),
            ),
        );
        assert!(t.attached("box", &e.effects).is_none());
        t.alias("callback".into(), "box[EventPlayer()]".into(), "id".into());
        assert_eq!(t.attached("box", &e.effects).unwrap().2, "id");
        t.alias(
            "callback".into(),
            "box[EventPlayer()]".into(),
            "other".into(),
        );
        assert!(t.attached("box", &e.effects).is_none());
    }

    #[test]
    fn selection_must_follow_insertion() {
        let (_, mut e, _) = click();
        e.args = vec!["c_triggerControlTypeListBox".into()];
        e.effects.clear();
        e.setters.pop();
        e.setters.push((
            "DialogControlAddItem".into(),
            vec!["PlayerGroupAll()".into()],
        ));
        e.setters.push((
            "DialogControlSelectItem".into(),
            vec!["PlayerGroupAll()".into(), "1".into()],
        ));
        assert_eq!(e.list().unwrap().1, 1);
        e.setters.swap(2, 3);
        assert!(e.list().is_none());
        e.setters[2].1.pop();
        assert!(e.list().is_none());
    }
}
