//! Assemble shared UI in declaration order. One physical object may have
//! several player aliases. Reserve the entire family before emitting a parent.
use super::{
    dialog_families::{invalid, text},
    Failure,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use ums_galaxy::transfer::{
    registry::{
        layout::{Broadcast, Window},
        Inventory,
    },
    shared::{self, Factory, Pass, Shared, Stock},
    shared_hosts::{Family, Field},
    shared_projection::{Descriptor, Role},
    shared_retirement::{Effects, Facts, Item, State},
    shared_routes::{Evidence, Registration, Routes},
    Names, Routes as Owners,
};

macro_rules! decode {
    ($v:expr) => {
        serde_json::from_value($v.clone()).map_err(invalid)?
    };
}

mod attached;
fn populated(v: &Value) -> bool {
    match v {
        Value::Array(a) => !a.is_empty(),
        Value::String(s) => !s.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64() != Some(0),
        Value::Null => false,
    }
}
fn rows<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v[k].as_array().into_iter().flatten()
}

fn routes(tree: &Value) -> Result<Routes, Failure> {
    let checks: Vec<(String, String)> = decode!(tree["sharedChecks"]);
    let used = !checks.is_empty();
    let mut routes = Routes::new(tree["sharedStartup"] == true, checks);
    if used {
        for event in rows(tree, "triggers") {
            routes.add(Registration {
                owner: decode!(event["owner"]),
                handle: decode!(event["handle"]),
                callback: decode!(event["callback"]),
                name: text(&event["name"])?,
                args: decode!(event["args"]),
            });
        }
    }
    Ok(routes)
}

type Uses = HashMap<String, Vec<String>>;
fn evidence(info: &Value, name: &str, parent: &str, uses: &Uses) -> Result<Evidence, Failure> {
    Ok(Evidence {
        raw: info["create"] == "DialogControlCreate",
        args: decode!(info["arguments"]),
        setters: decode!(info["setters"]),
        effects: uses.get(name).cloned().unwrap_or_default(),
        parent: uses.get(parent).cloned().unwrap_or_default(),
    })
}

pub(super) fn facts(w: &Value) -> Result<(Inventory, Facts), Failure> {
    let mut inventory = Inventory {
        sites: decode!(w["widgetOwners"]),
        destroyed: decode!(w["destroyed"]),
        writes: decode!(w["invalidWrites"]),
        ..Default::default()
    };
    inventory.registrations = decode!(w["registrations"]);
    for row in rows(w, "rawControls") {
        inventory.native.push((decode!(row[0]), text(&row[1])?));
    }
    let mut facts = Facts::default();
    for row in rows(w, "windowEffects") {
        inventory.layout.windows.push(Window {
            name: text(&row[0])?,
            count: decode!(row[1]),
            writes: decode!(row[2]),
            children: populated(&row[3]),
            escaped: populated(&row[4]),
        });
    }
    for row in rows(w, "broadcasts") {
        let name = text(&row["name"])?;
        let chain: Vec<String> = decode!(row["chain"]);
        facts
            .origins
            .entry(name.clone())
            .or_default()
            .push(chain.first().cloned().unwrap_or_default());
        inventory.layout.broadcasts.push(Broadcast {
            name,
            chain,
            kind: text(&row["kind"])?,
        });
    }
    for row in rows(w, "controlEffects") {
        facts.effects.insert(
            text(&row[0])?,
            Effects {
                makers: decode!(row[1]),
                writes: decode!(row[2]),
                read: populated(&row[3]),
                opaque: populated(&row[4]),
            },
        );
    }
    Ok((inventory, facts))
}

struct Object {
    kind: String,
    width: usize,
    body: String,
    shared: Shared,
}
impl Object {
    fn emit(&self, path: &str) -> Result<Value, Failure> {
        let emit = |pass| {
            self.shared
                .emit(
                    path,
                    &self.kind,
                    path.ends_with("[i0]").then_some(self.width),
                    pass,
                    false,
                )
                .map_err(Failure::InvalidPlan)
        };
        let validator = if self.shared.window {
            shared::window_validator(path, self.width).map_err(Failure::InvalidPlan)?
        } else {
            String::new()
        };
        Ok(
            json!({"path":path,"kind":self.kind,"constructor":self.body,"validator":validator,
            "host": self.shared.host, "retired": self.shared.factory.as_ref().and_then(|f| f.retired.as_ref()),
            "save":emit(Pass::Save)?,"check":emit(Pass::Check)?,"prepare":emit(Pass::Prepare)?,
            "restore":emit(Pass::Restore)?,"readback":if matches!(self.shared.stock,Stock::None){String::new()}else{emit(Pass::Readback)?}}),
        )
    }
}

pub(super) struct Scope<'a> {
    pub data: &'a Value,
    pub fields: &'a [Field],
    pub owners: &'a Owners,
    pub families: BTreeMap<usize, Family>,
    pub excluded: Names,
    pub startup: Names,
    pub source: &'a str,
}
impl Scope<'_> {
    pub fn compile(self, notes: &mut Vec<String>) -> Result<Vec<Value>, Failure> {
        let tree = self.data;
        let w = &tree["widgets"];
        let routes = routes(tree)?;
        let uses: Uses =
            serde_json::from_value::<Vec<(String, Vec<String>)>>(tree["sharedUses"].clone())
                .map_err(invalid)?
                .into_iter()
                .collect();
        let (inventory, facts) = facts(w)?;
        let surfaces: HashMap<_, _> = inventory
            .layout
            .windows
            .iter()
            .map(|s| {
                (
                    s.name.clone(),
                    (s.count, s.children, s.escaped, s.writes.clone()),
                )
            })
            .collect();
        let registry = inventory.compile().map_err(Failure::InvalidPlan)?;
        let tracked = !populated(w.get("unknownRetirement").unwrap_or(&w["all"]));
        let mut state = State {
            startup: self.startup,
            excluded: self.excluded,
            ..Default::default()
        };
        let mut widths = HashMap::new();
        for f in self.fields {
            if let Some(size) = f.width.as_ref().and_then(|n| n.parse::<usize>().ok()) {
                widths.insert(f.path.clone(), size);
            }
        }
        let mut entries = vec![];
        let mut items = vec![];
        let mut probes = HashMap::new();
        // Keep the AST ownership tokens intact for the retirement proof.
        for (i, row) in rows(tree, "sharedFactories").enumerate() {
            let name = text(&row[0])?;
            let r = &row[1];
            let parent = text(&r["parent"])?;
            let attr = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
            items.push(Item {
                known: uses.contains_key(&name),
                data: evidence(r, &name, &parent, &uses)?,
                name: name.clone(),
                parent: parent.clone(),
                single: populated(&r["single"]),
                decorated: populated(&r["before"]),
                caption: populated(&r["caption"]),
                constructor: text(&r["create"])?,
                host: attr("field"),
                callback: attr("closedCursor"),
            });
            if parent.starts_with('#') {
                continue;
            }
            if !name.starts_with('#') {
                entries.push((i, name, parent));
                continue;
            }
            if let Some(f) = self.families.get(&i) {
                if let Some(probe) = &f.probe {
                    state.hosts.insert(f.path.clone());
                    probes.insert(f.path.clone(), probe.clone());
                }
                entries.push((i, f.name.clone(), parent));
                for &j in &f.children {
                    entries.push((j, text(&tree["sharedFactories"][j][0])?, f.name.clone()));
                }
            }
        }
        let mut objects = BTreeMap::new();
        let mut order = vec![];
        for (index, name, parent) in entries {
            let info = &tree["sharedFactories"][index][1];
            let item = &items[index];
            let path = if item.single {
                name.clone()
            } else {
                format!("{name}[i0]")
            };
            let Some(kind) = self.owners.get(&path) else {
                continue;
            };
            let parent_path = if state.present.contains(&parent) {
                parent.clone()
            } else {
                format!("{parent}[i0]")
            };
            if !parent.is_empty() && !state.present.contains(&parent_path) {
                continue;
            }
            if state.hosts.contains(&path) || item.single {
                widths.insert(path.clone(), 1);
            }
            let width = |key: &str| {
                widths
                    .get(key)
                    .copied()
                    .ok_or_else(|| Failure::InvalidPlan(format!("Missing seat count for {key}")))
            };
            let derived = state.hosts.contains(&parent_path);
            let known = uses.contains_key(&name);
            let parent_known = uses.contains_key(&parent);
            let broadcast = tracked
                && known
                && !parent_known
                && item.constructor == "libNtve_gf_CreateDialogItemButton"
                && !populated(&w["opaqueRetirement"])
                && (parent == parent_path || derived)
                && registry.broadcast_owner(
                    &name,
                    &parent,
                    "c_triggerControlTypeButton",
                    &state.startup,
                    &state.excluded,
                    derived,
                );
            let mut data = evidence(info, &name, &parent, &uses)?;
            let mut scalar = None;
            if let Some((count, children, escaped, writes)) = surfaces.get(&parent) {
                if broadcast && !derived {
                    data.parent = writes.clone();
                }
                if tracked
                    && item.single
                    && parent == parent_path
                    && *count == 1
                    && !children
                    && !escaped
                    && writes.iter().all(|w| w == "DialogSetVisible")
                {
                    scalar = facts.effects.get(&name).map(|ops| Effects {
                        makers: ops.makers.clone(),
                        writes: ops.writes.clone(),
                        read: ops.read,
                        opaque: ops.opaque,
                    });
                }
            }
            let descriptor = Descriptor {
                width: width(if parent.is_empty() {
                    &path
                } else {
                    &parent_path
                })?,
                excluded: state.excluded.contains(&name),
                parent_window: state.windows.contains(&parent_path),
                host: probes.remove(&path),
                name,
                parent,
                parent_path,
                path: path.clone(),
                kind: kind.clone(),
                constructor: item.constructor.clone(),
                derived,
                single: item.single,
                known,
                parent_known,
                broadcast,
                scalar,
                before: if item.decorated {
                    decode!(info["before"])
                } else {
                    vec![]
                },
                data,
                caption: item.caption,
                style: populated(&info["captionStyle"]),
            };
            let (recipe, claims) = descriptor.plan(&routes);
            let mut factory = Factory {
                dependency: recipe.guard,
                decorate: item.decorated,
                ..Default::default()
            };
            let mut stock = Stock::None;
            for role in claims.roles {
                match role {
                    Role::Window => {
                        state.windows.insert(path.clone());
                    }
                    Role::Owner => {
                        state.owners.insert(path.clone());
                    }
                    Role::Edit => stock = Stock::Edit,
                    Role::SeatCaption => stock = Stock::Caption { active: false },
                    Role::NativeLabel => {
                        stock = Stock::Artwork {
                            kind: "Label".into(),
                            derived: false,
                        }
                    }
                    Role::Label => stock = Stock::Label,
                    Role::Check => {
                        stock = Stock::CheckBox;
                        state.checkboxes.insert(path.clone());
                    }
                    Role::RawButton => factory.release = true,
                    Role::Button => stock = Stock::Button,
                    Role::Broadcast => {
                        factory.release = true;
                        state.buttons.insert(path.clone());
                    }
                }
            }
            if let Some(art) = claims.artwork {
                state.artwork.insert(path.clone());
                stock = Stock::Artwork {
                    kind: art.into(),
                    derived: false,
                };
            }
            if !matches!(stock, Stock::None) {
                state.stock.insert(path.clone());
            }
            if !state.present.insert(path.clone()) {
                return Err(Failure::InvalidPlan(format!(
                    "Duplicate shared factory {path}"
                )));
            }
            let shared = Shared {
                factory: Some(factory),
                stock,
                window: state.windows.contains(&path),
                owner: state.owners.contains(&path),
                host: state.hosts.contains(&path),
            };
            objects.insert(
                path.clone(),
                Object {
                    kind: kind.clone(),
                    body: recipe.body,
                    width: width(&path)?,
                    shared,
                },
            );
            order.push(path);
            notes.extend(claims.notes);
        }
        let plan = state.plan(&items, &facts, &routes, self.source);
        // Retirement proofs refer only to the same set of projected constructors.
        fn lookup<'a>(
            objects: &'a mut BTreeMap<String, Object>,
            path: &str,
        ) -> Result<&'a mut Object, Failure> {
            objects
                .get_mut(path)
                .ok_or_else(|| Failure::InvalidPlan(format!("Missing shared constructor {path}")))
        }
        for (path, name) in plan.close {
            let entry = &mut lookup(&mut objects, &path)?.shared;
            entry.window = true;
            entry
                .factory
                .as_mut()
                .ok_or_else(|| Failure::InvalidPlan("Missing shared dependency".into()))?
                .retired = Some(name);
        }
        for path in plan.boxes {
            lookup(&mut objects, &path)?.shared.stock = Stock::CheckBox;
        }
        for (path, (kind, _)) in &plan.lists {
            lookup(&mut objects, path)?.shared.stock = Stock::List(kind.clone());
        }
        for change in plan.changes {
            let entry = lookup(&mut objects, &change.path)?;
            if let Some(art) = change.art {
                entry.body += &art.owner;
                entry.shared.owner = true;
                entry.shared.stock = Stock::Artwork {
                    kind: art.kind.into(),
                    derived: true,
                };
            }
            entry
                .shared
                .factory
                .as_mut()
                .ok_or_else(|| Failure::InvalidPlan("Missing shared dependency".into()))?
                .dependency += &change.dependency;
        }
        notes.extend(plan.notes);
        let mut output = order
            .into_iter()
            .map(|path| {
                let mut step = objects[&path].emit(&path)?;
                if let Some(list) = plan.lists.get(&path) {
                    step["list"] = json!(list);
                }
                Ok::<_, Failure>(step)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if tracked
            && !populated(&w["opaqueRetirement"])
            && populated(&tree["attachedButtons"])
            && tree["sharedStartup"] == true
        {
            output.extend(
                attached::Group {
                    tree,
                    owners: self.owners,
                    state: &state,
                    registry: &registry,
                    uses: &uses,
                    widths: &widths,
                }
                .bind(routes, notes)?,
            );
        }
        Ok(output)
    }
}

#[test]
fn scalar_sibling_and_single_seat_array_use_different_expressions() {
    let obj = Object {
        kind: "Control".into(),
        width: 1,
        body: "".into(),
        shared: Shared::default(),
    };
    let scalar = obj.emit("icon").unwrap();
    let array = obj.emit("icon[i0]").unwrap();
    for pass in ["save", "check", "prepare"] {
        let bare = scalar[pass].as_str().unwrap();
        assert!(bare.contains("icon") && !bare.contains("icon[i0]"));
        assert!(array[pass].as_str().unwrap().contains("icon[i0]"));
    }
}
