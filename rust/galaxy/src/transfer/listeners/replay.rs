//! A sealed AST block has two different orders. Allocate its replacement
//! triggers in InitMap order, then register events in statement order.
use super::{journal, Callbacks, Entry};
use crate::{inventory::region_keys::address, keys::binding_key, templates::render};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct Batch {
    pub guard: String,
    pub ops: Vec<Vec<String>>,
    pub handlers: Callbacks,
}

fn shape(args: &[String]) -> Result<String, String> {
    match args {
        [kind, a, b, c, d] if kind == "rect" => Ok(format!("RegionRect({a},{b},{c},{d})")),
        [kind, x, y, r] if kind == "circle" => Ok(format!("RegionCircle(Point({x},{y}),{r})")),
        _ => Err("Unknown region constructor".into()),
    }
}

pub(super) fn same_record(name: &str, guard: &str) -> bool {
    matches!((name.split_once('.'),guard.split_once('.')), (Some((a,b)),Some((c,d)))
        if a==c && b!=d && !name.contains('[') && !guard.contains('[') && !b.contains('.') && !d.contains('.'))
}

pub(super) fn initial_shape(args: &[String]) -> Result<String, String> {
    for v in args.iter().skip(1) {
        let number = v.strip_prefix('-').unwrap_or(v);
        if !number.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            || number.parse::<f64>().is_err()
        {
            return Err("Invalid initial region literal".into());
        }
    }
    shape(args)
}

pub fn bindings(ops: &[Vec<String>]) -> Result<Vec<Entry>, String> {
    let mut result = vec![];
    for op in ops {
        if op.first().is_none_or(|tag| tag != "bind") {
            continue;
        }
        let [_, area, handler, direction] = op.as_slice() else {
            return Err("Malformed region registration".into());
        };
        if !matches!(direction.as_str(), "true" | "false") {
            return Err(format!("Invalid region event direction for {handler}"));
        }
        result.push((handler.clone(), area.clone(), direction.clone()));
    }
    Ok(result)
}

#[derive(Default)]
struct Blocks {
    locals: Vec<String>,
    owners: Vec<String>,
    live: Vec<String>,
    records: Vec<String>,
    initial: Vec<String>,
    existing: Vec<String>,
    bounds: Vec<String>,
    inactive: Vec<String>,
    fresh: Vec<String>,
    swap: Vec<String>,
    clear: Vec<String>,
    create: Vec<String>,
    publish: Vec<String>,
    events: Vec<String>,
}

impl Blocks {
    fn handlers(&mut self, handlers: &Callbacks) {
        let mut staged = vec![];
        for (i, (name, callback)) in handlers.iter().enumerate() {
            let local = format!("umsbNew{i}");
            self.locals.push(format!("    trigger {local};"));
            self.owners.push(format!(r#"    if ({name}==null || TriggerGetFunction({name})!="{callback}") {{ return false; }}"#));
            self.inactive.push(format!(
                "    if (TriggerActiveCount({name})!=0) {{ return false; }}"
            ));
            self.fresh
                .push(format!(r#"    {local}=TriggerCreate("{callback}");"#));
            // Any failed allocation must leave every live trigger untouched.
            self.fresh.push(format!(
                "    if ({local}==null) {{ {} return false; }}",
                staged.join(" ")
            ));
            self.fresh
                .push(format!("    TriggerEnable({local},false);"));
            staged.push(format!("TriggerDestroy({local});"));
            self.fresh.push(render(
                galaxy!("RegionFresh50").trim(),
                &[
                    ("fresh", &local),
                    ("callback", callback),
                    ("cleanup", &staged.join(" ")),
                ],
            ));
            self.swap
                .push(format!("    TriggerDestroy({name}); {name}={local};"));
        }
    }

    fn area(&mut self, name: &str, local: &str, code: i32, initial: Option<String>) {
        self.locals.push(format!("    region {local};"));
        let key = address(name);
        let bounds = render(
            galaxy!("RegionBounds49"),
            &[("area", local), ("key", &format!("RB49{key}"))],
        );
        if let Some(recipe) = initial {
            // Both states own the same field key. Recreate the startup
            // geometry privately before detaching any live subscribers.
            self.live
                .push(format!("    if ({name}==null) {{ return false; }}"));
            self.records.push(format!(
                r#"        if (UMS_LoadInt("{key}")!={code}) {{ return false; }}"#
            ));
            self.initial.push(format!("        if (phase==1 || (phase==2 && !absent)) {{ {local}={recipe}; }}\n        else {{ {local}={name}; }}\n        if ({local}==null) {{ return false; }}\n{bounds}"));
            self.clear.push(format!("    {name}={local};"));
        } else {
            self.live.push(format!(
                "    if (({name}==null)!=absent) {{ return false; }}"
            ));
            self.records.push(format!(r#"        if (wanted) {{ if (UMS_LoadInt("{key}")!=1) {{ return false; }} }} else if (UMS_LoadInt("{key}")!={code}) {{ return false; }}"#));
            self.clear.push(format!("    {name}=null;"));
        }
        self.existing.push(format!("    {local}={name};"));
        self.bounds.push(bounds);
        self.publish.push(format!("    {name}={local};"));
    }

    fn finish(self, idx: usize, guard: &str, inverted: bool) -> String {
        render(
            galaxy!("RegionBatch49"),
            &[
                ("guardKey", &binding_key(guard, "bool")),
                ("guard", guard),
                ("id", &idx.to_string()),
                ("negate", if inverted { "!" } else { "" }),
                ("absentBit", if inverted { "0" } else { "1" }),
                ("presentBit", if inverted { "1" } else { "0" }),
                ("locals", &self.locals.join("\n")),
                ("owners", &self.owners.join("\n")),
                ("live", &self.live.join("\n")),
                ("records", &self.records.join("\n")),
                (
                    "initial",
                    &if self.initial.is_empty() {
                        String::new()
                    } else {
                        format!("    if (wanted) {{\n{}\n    }}\n", self.initial.join("\n"))
                    },
                ),
                ("existing", &self.existing.join("\n")),
                ("bounds", &self.bounds.join("\n")),
                ("inactive", &self.inactive.join("\n")),
                ("fresh", &self.fresh.join("\n")),
                ("swap", &self.swap.join("\n")),
                ("clear", &self.clear.join("\n")),
                ("create", &self.create.join("\n")),
                ("publish", &self.publish.join("\n")),
                ("events", &self.events.join("\n")),
            ],
        )
    }
}

impl Batch {
    pub fn render(
        &self,
        idx: usize,
        keys: &HashMap<String, i32>,
        observed: bool,
    ) -> Result<String, String> {
        let entries = bindings(&self.ops)?;
        let targets: HashSet<_> = entries.iter().map(|(h, _, _)| h).collect();
        if targets.is_empty()
            || self.handlers.len() != targets.len()
            || targets != self.handlers.iter().map(|(h, _)| h).collect()
        {
            return Err(format!("Incorrect region handlers for {}", self.guard));
        }
        let mut blocks = Blocks::default();
        if self
            .ops
            .iter()
            .any(|op| op.first().is_some_and(|s| s == "union"))
        {
            blocks.locals.push("    region umsbPart;".into());
        }
        blocks.handlers(&self.handlers);
        let mut names = HashMap::new();
        let mut initial = HashMap::new();
        for op in &self.ops {
            if let [tag, name, args @ ..] = op.as_slice() {
                if tag == "initial"
                    && (!same_record(name, &self.guard)
                        || initial.insert(name, initial_shape(args)?).is_some())
                {
                    return Err(format!("Invalid initial region {name}"));
                }
            }
        }
        // Keep the AST slot index even when the guard precedes the constructors.
        for (i, op) in self.ops.iter().enumerate() {
            if let [tag, name, ..] = op.as_slice() {
                if tag != "create" {
                    continue;
                }
                let local = format!("umsbArea{i}");
                let code = keys
                    .get(name)
                    .ok_or_else(|| format!("Missing shared region identity {name}"))?;
                blocks.area(name, &local, *code, initial.remove(name));
                if names.insert(name, local).is_some() {
                    return Err(format!("Duplicate region owner {name}"));
                }
            }
        }
        let mut guard = None;
        let mut active = HashSet::new();
        for op in &self.ops {
            let [tag, name, args @ ..] = op.as_slice() else {
                return Err("Malformed region instruction".into());
            };
            match tag.as_str() {
                "clear"
                    if name == &self.guard
                        && guard.is_none()
                        && (args.is_empty() || args == ["inverted"]) =>
                {
                    guard = Some(!args.is_empty())
                }
                "vacant" if !names.contains_key(name) && args.is_empty() => {
                    let key = address(name);
                    blocks
                        .live
                        .push(format!("    if ({name}!=null) {{ return false; }}"));
                    blocks.records.push(format!(
                        r#"    if (UMS_LoadInt("{key}")!=1) {{ return false; }}"#
                    ));
                }
                "create" => {
                    let local = &names[name];
                    blocks.create.push(format!(
                        "    {local}={}; if ({local}==null) {{ return false; }}",
                        shape(args)?
                    ));
                    active.insert(name);
                }
                "initial" if active.contains(name) => {}
                "union" if active.contains(name) => {
                    blocks.create.push(format!(
                        "    umsbPart={}; if (umsbPart==null) {{ return false; }}",
                        shape(args)?
                    ));
                    blocks
                        .create
                        .push(format!("    RegionAddRegion({},umsbPart);", names[name]));
                }
                "bind" if active.contains(name) => {
                    blocks.events.push(format!(
                        "    TriggerAddEventUnitRegion({},null,{name},{});",
                        args[0], args[1]
                    ));
                }
                // Independent shapes continue to use their private codec.
                "private" => {
                    shape(args)?;
                }
                _ => return Err(format!("Invalid region instruction {tag} for {name}")),
            }
        }
        let inverted = guard.ok_or_else(|| format!("Missing region guard {}", self.guard))?;
        if observed {
            let proof = journal(idx, &entries, &self.handlers)?;
            blocks.live.push(proof.verify);
            blocks.clear.push(proof.release);
            for (event, record) in blocks.events.iter_mut().zip(proof.records) {
                event.push('\n');
                event.push_str(&record);
            }
        }
        Ok(blocks.finish(idx, &self.guard, inverted))
    }
}
