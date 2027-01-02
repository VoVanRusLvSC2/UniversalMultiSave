//! Pair map-level XML actions with executable Recovery statements. Build the
//! entire change set before handing either representation back to the editor.
use crate::{
    calls::Syntax,
    declarations::{declarations, Detail},
    frames::registrations::patch,
    keys::fingerprint,
    templates::{fill, sections},
    tokens, Kind,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

pub mod clocks;
pub mod conditions;
pub mod countdown;
pub mod named;
pub mod players;
pub mod rewind;
pub mod screens;
pub mod selectors;
static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("EventBindings")));
pub type EventSite = (usize, usize, String, Vec<String>);
pub type EditedScripts = Vec<(usize, String)>;

#[derive(Default)]
pub struct Output {
    pub code: String,
    pub runtime: String,
    pub diagnostics: String,
}

impl Output {
    pub fn retain(&mut self, category: &str, name: &str, reason: &str) {
        self.diagnostics
            .push_str(&format!("Native{category}\t0\t{name} ({reason})\n"));
    }
}

#[derive(Hash, PartialEq, Eq)]
struct Signature<'a> {
    kind: &'a str,
    target: &'a str,
    args: &'a [String],
}

impl<'a> Signature<'a> {
    fn parse(site: &'a EventSite) -> Result<Self, String> {
        let kind = match site.2.as_str() {
            "TriggerAddEventTimer" => "Timer",
            "TriggerAddEventDialogControl" => "DialogControl",
            _ => return Err("Unknown binding event type".into()),
        };
        let Some((target, args)) = site.3.split_first() else {
            return Err("Missing binding target".into());
        };
        Ok(Self { kind, target, args })
    }

    fn handle(&self) -> Option<&str> {
        let value = match (self.kind, self.args) {
            ("Timer", [timer]) => timer,
            ("DialogControl", [player, control, event])
                if (player == "c_playerAny" || digits(player))
                    && named(event, "c_triggerControlEventType") =>
            {
                control
            }
            _ => return None,
        };
        stable_handle(value).then_some(value)
    }

    // The UMS12 key was defined using a tuple of three single-quoted
    // strings. Inputs are restricted identifiers, literal paths and integers.
    fn key(&self, args: &str) -> String {
        let material = format!("('{}', '{}', '{}')", self.kind, self.target, args);
        format!("UE20{}", &fingerprint(&material)[..12])
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|n| n.is_ascii_digit())
}

fn named(value: &str, prefix: &str) -> bool {
    value
        .strip_prefix(prefix)
        .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c == '_' || c.is_alphanumeric()))
}

// Restrict replay to literal paths. Evaluating an authored subscript again
// can select a different object or repeat a side effect after load.
fn stable_handle(value: &str) -> bool {
    let mut ts = tokens(value);
    let mut pos = 0;
    let mut next = || {
        let t = ts.next()?.ok()?;
        if t.start != pos {
            return None;
        }
        pos = t.end;
        Some(t.text)
    };
    if !next().is_some_and(|s| named(s, "gv_")) {
        return false;
    }
    while let Some(t) = next() {
        match t {
            "." if next().is_some_and(|s| named(s, "lv_")) => {}
            "[" if next().is_some_and(digits) && next() == Some("]") => {}
            _ => return false,
        }
    }
    pos == value.chars().count()
}

#[derive(Default)]
struct Endpoints<'a> {
    targets: HashSet<&'a str>,
    handlers: HashMap<&'a str, usize>,
    removed: HashSet<&'a str>,
    retired_ui: bool,
    symbols: HashSet<&'a str>,
}

impl<'a> Endpoints<'a> {
    fn inspect(source: &'a str) -> Result<Self, String> {
        let mut result = Self::default();
        for decl in declarations(source)? {
            if matches!(decl.detail,Detail::Variable{kind:"trigger",ref dimensions} if dimensions.is_empty())
            {
                result.targets.insert(decl.name);
            }
        }
        let syntax = Syntax::parse(source)?;
        let ts = &syntax.items;
        let mut i = 0;
        while i < ts.len() {
            let t = &ts[i];
            if t.text == "bool"
                && ts.get(i + 1).is_some_and(|n| n.kind == Kind::Name)
                && ts.get(i + 2..i + 10).is_some_and(|w| {
                    w.iter().map(|t| t.text).eq([
                        "(",
                        "bool",
                        "testConds",
                        ",",
                        "bool",
                        "runActions",
                        ")",
                        "{",
                    ])
                })
            {
                if let Some(target) = ts[i + 1].text.strip_suffix("_Func") {
                    *result.handlers.entry(target).or_default() += 1;
                }
            }
            i = syntax.closes[i].max(i) + 1;
        }
        for (i, t) in ts.iter().enumerate() {
            if t.kind != Kind::Name {
                continue;
            }
            if t.text.starts_with("UMSE_") {
                result.symbols.insert(t.text);
            }
            if !ts.get(i + 1).is_some_and(|next| next.text == "(") {
                continue;
            }
            match t.text {
                "TriggerDestroy" => {
                    // A nested parenthesized argument must not conceal a destruction.
                    for arg in &ts[i + 2..syntax.closes[i + 1]] {
                        if result.targets.contains(arg.text) {
                            result.removed.insert(arg.text);
                        }
                    }
                }
                "DialogDestroy"
                | "DialogDestroyAll"
                | "DialogControlDestroy"
                | "DialogControlDestroyAll" => result.retired_ui = true,
                _ => {}
            }
        }
        Ok(result)
    }

    fn supports(&self, sig: &Signature, label: &str) -> bool {
        self.targets.contains(sig.target)
            && self.handlers.get(sig.target) == Some(&1)
            && !self.removed.contains(sig.target)
            && (sig.kind == "Timer" || !self.retired_ui)
            && !self.symbols.contains("UMSE_IO")
            && ["Proxy", "Event", "Bind"]
                .iter()
                .all(|suffix| !self.symbols.contains(format!("{label}{suffix}").as_str()))
    }
}

pub fn bindings(
    source: &str,
    sites: &[EventSite],
    snippets: &[(String, Vec<EventSite>)],
) -> Result<(Output, EditedScripts), String> {
    let mut output = Output::default();
    let mut gui = HashMap::<_, Vec<_>>::new();
    for (id, (_, actions)) in snippets.iter().enumerate() {
        for site in actions {
            gui.entry(Signature::parse(site)?)
                .or_default()
                .push((id, site.0, site.1));
        }
    }
    if gui.is_empty() || sites.is_empty() {
        output.code = source.to_owned();
        return Ok((output, vec![]));
    }
    let mut counts = HashMap::new();
    for site in sites {
        *counts.entry(Signature::parse(site)?).or_insert(0usize) += 1;
    }
    let owners = Endpoints::inspect(source)?;
    let mut declarations = BTreeSet::new();
    let mut entries = Vec::new();
    let mut helpers = Vec::new();
    let mut edits = Vec::new();
    let mut actions = BTreeMap::<usize, Vec<_>>::new();
    for site in sites {
        let sig = Signature::parse(site)?;
        let Some(nodes) = gui.get(&sig) else { continue };
        let (kind, target) = (sig.kind, sig.target);
        let label = format!("UMSE_{}", helpers.len() + 1);
        let Some(handle) = sig
            .handle()
            .filter(|_| nodes.len() == 1 && counts[&sig] == 1 && owners.supports(&sig, &label))
        else {
            output.diagnostics.push_str(&format!(
                "NativeEvent\t{kind}\t{target} (unsafe or ambiguous registration)\n"
            ));
            continue;
        };
        let args = sig.args.join(", ");
        let key = sig.key(&args);
        let condition = format!("{handle}{}", if kind == "Timer" { "!=null" } else { ">0" });
        let values = [
            ("label", label.as_str()),
            ("target", target),
            ("condition", &condition),
            ("args", &args),
            ("kind", kind),
            ("key", &key),
        ];
        declarations.insert(fill(PARTS["forward"], &values));
        helpers.push(format!("\n{}\n", fill(PARTS["listener"], &values)));
        entries.push(fill(PARTS["entry"], &values));
        let invocation = fill(PARTS["invoke"], &values);
        edits.push((site.0, site.1, invocation.clone()));
        let (id, begin, end) = nodes[0];
        actions
            .entry(id)
            .or_default()
            .push((begin, end, invocation));
        output
            .diagnostics
            .push_str(&format!("BoundEvent\t{kind}\t{target} via {handle}\n"));
    }
    if !helpers.is_empty() {
        let definitions = declarations
            .into_iter()
            .chain(helpers)
            .collect::<Vec<_>>()
            .join("\n");
        let io = fill(PARTS["io"], &[("entries", &entries.join("\n"))]);
        output.runtime = format!("{definitions}\n{io}\n");
    }
    output.code = patch(source, edits)?;
    let changed = actions
        .into_iter()
        .map(|(i, edits)| Ok((i, patch(&snippets[i].0, edits)?)))
        .collect::<Result<_, String>>()?;
    Ok((output, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_constant_ui_paths_can_be_replayed() {
        for good in ["gv_wave", "gv_panels[2].lv_buttons[0][1]"] {
            assert!(stable_handle(good), "{good}");
        }
        for bad in [
            "gv_",
            "gv_x[Next()]",
            "gv_x /*gap*/",
            "gv_x+1",
            "gv_x.lv_",
            "gv_x[lv_i]",
        ] {
            assert!(!stable_handle(bad), "{bad}");
        }
    }

    #[test]
    fn listener_bank_key_matches_ums12() {
        let sig = Signature {
            kind: "Timer",
            target: "gt_Expired",
            args: &[],
        };
        assert_eq!(sig.key("gv_wave"), "UE20e9064861402a");
    }

    #[test]
    fn unsafe_binding_leaves_both_representations_intact() {
        let action = "TriggerAddEventTimer(gt_Expired, gv_wave);";
        let site = (
            0,
            action.len(),
            "TriggerAddEventTimer".into(),
            vec!["gt_Expired".into(), "gv_wave".into()],
        );
        let gui = vec![(action.to_owned(), vec![site.clone()])];
        for extra in ["TriggerDestroy((gt_Expired));", "int UMSE_1Proxy;"] {
            let code=format!("trigger gt_Expired; bool gt_Expired_Func(bool testConds,bool runActions){{return true;}} void Init(){{{extra}{action}}}");
            let start = code.find(action).unwrap();
            let mut in_script = site.clone();
            in_script.0 = start;
            in_script.1 += start;
            let (out, edits) = bindings(&code, &[in_script], &gui).unwrap();
            assert!(edits.is_empty() && out.runtime.is_empty());
            assert_eq!(out.code, code);
            assert!(out.diagnostics.contains("unsafe or ambiguous"));
        }
    }
}
