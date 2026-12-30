//! Capture private panels whose children survive an asynchronous callback.
//! Claims come from Recovery. Reparse constructor fragments before publishing
//! them so replay can never use the loader's last-created handles.
use super::{
    decode, input, invalid, json, literal, optional, Analysis, Failure, Positions, Scalar, Session,
    Value,
};
use crate::projection::{name, number, rows};
use std::collections::BTreeMap;
use ums_galaxy::{
    inventory::widget_sites::{fragment::Fragment, Syntax},
    keys::{binding_key, fingerprint},
    source::ScalarText,
    tokens,
    transfer::registry::layout::{isolated_windows, Window},
};

pub(crate) mod reused;

const LABEL: &str = "libNtve_gf_CreateDialogItemLabel";
const IMAGE: &str = "libNtve_gf_CreateDialogItemImage";
pub type Recipe = (String, String, String, Vec<String>);
pub type Label = (String, String, String, String, Vec<String>);
pub type Variant = (String, String, String, Vec<String>, String);
#[derive(Default)]
pub struct Panels {
    pub registered: super::private_widgets::Private,
    /// Public slot, independent image handle and its saved routing bit.
    pub image_routes: Vec<(String, String, String)>,
    pub families: Vec<Recipe>,
    pub labels: Vec<Label>,
    pub variants: Vec<Variant>,
}

type Edit = (usize, usize, String);
struct Source<'a> {
    view: ScalarText<'a>,
    length: usize,
    pos: Positions,
}
impl<'a> Source<'a> {
    fn new(source: &'a str, masked: &str) -> Self {
        Self {
            view: ScalarText::new(source),
            length: source.chars().count(),
            pos: Positions::new(masked),
        }
    }
    fn at(&self, v: &Value) -> Result<usize, Failure> {
        let n = self.pos.scalar(number(v)?);
        if n > self.length {
            return Err(invalid("Invalid panel offset"));
        }
        Ok(n)
    }
    fn span(&self, a: usize, b: usize) -> Result<&'a str, Failure> {
        if a > b || b > self.length {
            return Err(invalid("Invalid panel span"));
        }
        Ok(self.view.slice(a, b))
    }
    fn after(&self, n: usize) -> bool {
        n > 0 && self.view.slice(n - 1, n) == ";"
    }
    fn apply(&self, mut edits: Vec<Edit>) -> Result<String, Failure> {
        edits.sort();
        let mut out = String::new();
        let mut cursor = 0;
        for (a, b, text) in edits {
            out.push_str(self.span(cursor, a)?);
            out.push_str(&text);
            cursor = b;
        }
        out.push_str(self.span(cursor, self.length)?);
        Ok(out)
    }
}

fn strings(v: &Value) -> Result<Vec<String>, Failure> {
    v.as_array()
        .ok_or_else(|| invalid("Invalid panel arguments"))?
        .iter()
        .map(name)
        .collect()
}

/// A placement read can be discharged only if all dependants already
/// have independent surface proofs. Inferred hosts cannot justify other hosts.
pub(super) fn relative_hosts(
    w: &Value,
    others: &[String],
    links: &BTreeMap<String, String>,
    profiles: &mut BTreeMap<String, String>,
) -> Result<ums_galaxy::transfer::Routes, Failure> {
    let mut out = ums_galaxy::transfer::Routes::new();
    if links.is_empty() {
        return Ok(out);
    }
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (child, parent) in links {
        groups.entry(parent).or_default().push(child);
    }
    let mut counts = BTreeMap::new();
    for r in rows(w, "relativeOnly")? {
        counts.insert(name(&r[0])?, crate::projection::number(&r[1])?);
    }
    let mut additions = BTreeMap::new();
    for (parent, children) in groups {
        if parent.contains('[')
            || links.contains_key(parent)
            || counts.get(parent) != Some(&children.len())
            || children.iter().any(|c| {
                !profiles.get(*c).is_some_and(|s| {
                    !s.split(',')
                        .any(|op| matches!(op, "DialogSetFullscreen" | "DialogSetPosition"))
                })
            })
        {
            continue;
        }
        let mut surfaces = rows(w, "windowEffects")?
            .iter()
            .filter(|r| r[0] == parent.as_str());
        let Some(record) = surfaces.next() else {
            continue;
        };
        if surfaces.next().is_some()
            || record[4] != serde_json::json!(["DialogSetPositionRelative"])
        {
            continue;
        }
        let mut surface = record.clone();
        surface[4] = serde_json::json!([]);
        let mut facts = serde_json::Map::new();
        for key in ["registrations", "directWidgets", "shadows", "invalidWrites"] {
            facts.insert(key.to_owned(), w[key].clone());
        }
        facts.insert("windowEffects".into(), Value::Array(vec![surface]));
        if let Some(profile) = available(&Value::Object(facts), others)?.remove(parent) {
            additions.insert(parent.clone(), profile);
            for child in children {
                out.insert(child.clone(), parent.clone());
            }
        }
    }
    profiles.extend(additions);
    Ok(out)
}

pub(super) fn available(
    facts: &Value,
    others: &[String],
) -> Result<BTreeMap<String, String>, Failure> {
    surface_profiles(facts, others, &Default::default())
}
pub(super) fn surface_profiles(
    facts: &Value,
    others: &[String],
    equivalent: &std::collections::HashMap<String, usize>,
) -> Result<BTreeMap<String, String>, Failure> {
    let mut sites = vec![];
    for key in ["registrations", "directWidgets"] {
        for r in rows(facts, key)? {
            sites.push((name(&r[0])?, name(&r[1])?, number(&r[2])?));
        }
    }
    let mut windows = vec![];
    let flag = |v: &Value| {
        v.as_array()
            .map(|a| !a.is_empty())
            .ok_or_else(|| invalid("Invalid panel effect flag"))
    };
    for r in rows(facts, "windowEffects")? {
        windows.push(Window {
            name: name(&r[0])?,
            count: number(&r[1])?,
            writes: strings(&r[2])?,
            children: flag(&r[3])?,
            escaped: flag(&r[4])?,
        });
    }
    let names = |key: &str| {
        facts[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(name)
            .collect::<Result<_, _>>()
    };
    Ok(isolated_windows(
        &windows,
        &sites,
        &others.join("\n"),
        &names("shadows")?,
        &names("invalidWrites")?,
        equivalent,
    )
    .into_iter()
    .collect())
}

impl Analysis<'_> {
    fn panel_fragment(
        &self,
        parser: &mut Session,
        body: &str,
        fields: &[&str],
    ) -> Result<Option<String>, Failure> {
        let f = Fragment {
            required: fields.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        self.project_family(parser, f, body)
    }
    pub(super) fn project_family(
        &self,
        parser: &mut Session,
        f: Fragment,
        body: &str,
    ) -> Result<Option<String>, Failure> {
        let code = f.source(body);
        let tree = decode(&parser.tree(self.cache, self.policy, code.clone())?)?;
        if !rows(&tree, "errors")?.is_empty() {
            return Ok(None);
        }
        let mut syntax = Syntax {
            literals: serde_json::from_value(tree["widgets"]["literalSlots"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?,
            slots: serde_json::from_value(tree["widgets"]["claimSlots"].clone())
                .map_err(|e| Failure::Query(e.to_string()))?,
            ..Default::default()
        };
        for r in rows(&tree["widgets"], "registrations")? {
            syntax
                .registrations
                .push((name(&r[0])?, name(&r[1])?, number(&r[2])?));
        }
        let mut calls = vec![];
        for r in rows(&tree, "calls")? {
            let (a, b, s) = (number(&r[0])?, number(&r[1])?, name(&r[3])?);
            syntax.ends.insert(a, b);
            if r[4] == 0 && matches!(s.as_str(), "DialogLastCreated" | "DialogControlLastCreated") {
                syntax.getters.insert(a, s.clone());
            }
            calls.push((a, b, s));
        }
        f.emit(&code, &syntax, &calls).map_err(Failure::InvalidPlan)
    }

    pub fn retain_labels(
        &mut self,
        source: &str,
        others: &[String],
        out: &mut Panels,
    ) -> Result<String, Failure> {
        if ![
            LABEL,
            "DialogControlLastCreated",
            "Wait",
            "libNtve_gf_SetDialogItemStyle",
        ]
        .iter()
        .all(|s| source.contains(s))
        {
            return Ok(source.into());
        }
        let masked = input(source.into());
        let text = Source::new(source, &masked);
        let plans = self.result(
            "umsDelayedLabels",
            &[Scalar::Text(masked), Scalar::Boolean(true)],
        )?;
        if plans.is_null() {
            return Ok(source.into());
        }
        let mut parser = self.project_session()?;
        let mut edits = vec![];
        for p in plans
            .as_array()
            .ok_or_else(|| invalid("Invalid label plans"))?
        {
            let owner = name(&p["field"])?;
            let key = fingerprint(&owner);
            if out.families.iter().any(|r| r.0 == owner)
                || source.contains(&key)
                || others
                    .iter()
                    .any(|s| s.contains(&owner) || s.contains(&key))
            {
                continue;
            }
            let child = format!("gv_umsLabel50_{key}");
            let local = format!("lv_umsLabel50_{key}");
            let (decl, start, capture, release) = (
                text.at(&p["decl"])?,
                text.at(&p["local"])?,
                text.at(&p["capture"])?,
                text.at(&p["release"])?,
            );
            if !(decl < start
                && start < capture
                && capture < release
                && text.after(decl)
                && text.after(capture)
                && text.span(start - 1, start)? == "{")
            {
                return Err(invalid("Stale label declaration"));
            }
            // Replayed captions are restored by the seat journal, not by running
            // the original expression with potentially different player resources.
            let label=format!("{LABEL}({owner},{}); {child}=DialogControlLastCreated(); libNtve_gf_SetDialogItemStyle({child},{},PlayerGroupAll());",strings(&p["childArgs"])?.join(","),name(&p["style"])?);
            let panel=format!("{}; {owner}=DialogLastCreated(); DialogSetImageVisible({owner},{}); DialogSetVisible({owner},PlayerGroupAll(),{}); {label}",name(&p["panel"])?,name(&p["image"])?,name(&p["visible"])?);
            let Some(together) = self.panel_fragment(&mut parser, &panel, &[&owner, &child])?
            else {
                continue;
            };
            let Some(alone) = self.panel_fragment(&mut parser, &label, &[&child])? else {
                continue;
            };
            for pair in rows(p, "targets")? {
                let (a, b) = (text.at(&pair[0])?, text.at(&pair[1])?);
                if a < capture
                    || b > release
                    || !text.span(a, b)?.starts_with("DialogControlLastCreated")
                {
                    return Err(invalid("Stale label read"));
                }
                edits.push((a, b, local.clone()));
            }
            edits.extend([
                (decl, decl, format!(" int {child};")),
                (start, start, format!("\n    int {local};")),
                (
                    capture,
                    capture,
                    format!(" {child}=DialogControlLastCreated(); {local}={child};"),
                ),
                (release, release, format!(" {local}=0;")),
            ]);
            out.families
                .push((owner.clone(), String::new(), together, vec![child.clone()]));
            out.families
                .push((child.clone(), owner.clone(), alone, vec![]));
            let mut effects = strings(&p["effects"])?;
            effects.sort();
            out.labels
                .push((name(&p["callback"])?, local, owner, child, effects));
        }
        text.apply(edits)
    }
    pub fn retain_variants(
        &self,
        source: &str,
        facts: &Value,
        others: &[String],
        out: &mut Panels,
    ) -> Result<String, Failure> {
        if ![IMAGE, "DialogControlSetSize", "DialogSetPosition", "Wait("]
            .iter()
            .all(|s| source.contains(s))
            || facts["unknownRetirement"] == true
            || facts["opaqueRetirement"] == true
        {
            return Ok(source.into());
        }
        let windows = available(facts, others)?;
        if windows.is_empty() {
            return Ok(source.into());
        }
        let bundle = self
            .frontend
            .bundle("variant_panels")
            .map_err(Failure::Query)?;
        let masked = input(source.into());
        let text = Source::new(source, &masked);
        let args = [
            Scalar::Text(masked),
            Scalar::Text(literal(&json!(windows.keys().collect::<Vec<_>>()))),
        ];
        let raw = optional(Session::new(bundle, false).query(
            self.cache,
            self.policy,
            "umsVariantPanels",
            &args,
        )?)?
        .ok_or_else(|| invalid("Invalid variant plans"))?;
        let plans = decode(&raw)?;
        let mut parser = self.project_session()?;
        let mut edits = vec![];
        'next: for p in plans
            .as_array()
            .ok_or_else(|| invalid("Invalid variant rows"))?
        {
            let owner = name(&p["owner"])?;
            let key = fingerprint(&owner);
            let ops = rows(p, "ops")?;
            if !ops.iter().any(|r| r[2] == "DialogControlSetSize")
                || out.families.iter().any(|r| r.0 == owner)
                || source.contains(&key)
                || others.iter().any(|s| s.contains(&key))
            {
                continue;
            }
            let profile = windows
                .get(&owner)
                .ok_or_else(|| invalid("Unregistered variant panel"))?;
            let (decl, local) = (text.at(&p["decl"])?, text.at(&p["local"])?);
            if !text.after(decl) || text.span(local, local + 1)? != "{" {
                return Err(invalid("Invalid variant declaration"));
            }
            let Some(panel) =
                self.panel_fragment(&mut parser, &strings(&p["init"])?.join(" "), &[&owner])?
            else {
                continue;
            };
            let mut children = vec![];
            let mut recipes = vec![];
            let mut changes = vec![];
            for (n, r) in rows(p, "images")?.iter().enumerate() {
                let child = format!("gv_umsVariant50_{key}_{n}");
                let bind = format!(" {child}=DialogControlLastCreated();");
                let fragment = format!("{IMAGE}({owner},{});{bind}", strings(&r[1])?.join(","));
                let Some(body) = self.panel_fragment(&mut parser, &fragment, &[&child])? else {
                    continue 'next;
                };
                let (end, a, b) = (text.at(&r[0])?, text.at(&r[2])?, text.at(&r[3])?);
                let words = tokens(text.span(a, b)?)
                    .map(|t| t.map(|x| x.text))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| invalid("Invalid panel parent"))?;
                if !text.after(end) || words != ["DialogLastCreated", "(", ")"] {
                    return Err(invalid("Stale variant image"));
                }
                changes.push((a, b, owner.clone()));
                changes.push((end, end, bind));
                recipes.push((child.clone(), owner.clone(), body, vec![]));
                children.push(child);
            }
            if children.is_empty() {
                continue;
            }
            let flag = format!("lv_umsVariant50_{key}");
            changes.push((local + 1, local + 1, format!("\n    bool {flag};")));
            changes.push((
                decl,
                decl,
                children.iter().map(|c| format!(" int {c};")).collect(),
            ));
            // Only the resumed worker uses saved identities. On the first execution
            // preserve the branch's original cursor and evaluation order.
            for op in ops {
                let (a, b) = (text.at(&op[0])?, text.at(&op[1])?);
                let op_name = name(&op[2])?;
                let original = text.span(a, b)?;
                if !original.starts_with(&op_name) || !text.after(b) {
                    return Err(invalid("Stale variant operation"));
                }
                let args = strings(&op[3])?.join(",");
                let restored = if op_name == "DialogSetPosition" {
                    let id = binding_key(&owner, "Dialog");
                    format!("if (UMSL47_Owns(\"{id}\",false,{owner}) && DataTableGetBool(true,\"UMS47.D.\"+IntToString({owner}))) {{ {op_name}({owner},{args}); }}")
                } else {
                    children.iter().map(|c|format!("if (UMSL48_OwnsChild(\"{}\",{c},{owner})) {{ {op_name}({c},{args}); }}",binding_key(c,"Control"))).collect::<Vec<_>>().join(" else ")
                };
                changes.push((
                    a,
                    b,
                    format!("if ({flag}) {{ {restored} }} else {{ {original} }}"),
                ));
            }
            edits.extend(changes);
            out.families
                .push((owner.clone(), String::new(), panel, children.clone()));
            out.families.extend(recipes);
            out.variants
                .push((owner, name(&p["fn"])?, flag, children, profile.clone()));
        }
        text.apply(edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn relative_reads_require_every_child_and_no_other_escapes() {
        let base = json!({
          "relativeOnly":[["anchor",2]],
          "registrations":[["anchor","Dialog",10]],
          "directWidgets":[],"invalidWrites":[],"shadows":[],
          "windowEffects":[["anchor",1,["DialogSetVisible"],[],["DialogSetPositionRelative"]]]
        });
        let links = BTreeMap::from([("a".into(), "anchor".into()), ("b".into(), "anchor".into())]);
        let valid = BTreeMap::from([
            ("a".into(), "constructor".into()),
            ("b".into(), "DialogSetImage".into()),
        ]);
        let mut profiles = valid.clone();
        let resolved = relative_hosts(&base, &[], &links, &mut profiles).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(profiles["anchor"], "DialogSetVisible");
        for (mut facts, child) in [
            (base.clone(), None),
            (base.clone(), Some("DialogSetPosition")),
            (base.clone(), Some("constructor")),
        ] {
            let mut profiles = valid.clone();
            if let Some(op) = child {
                profiles.insert("a".into(), op.into());
            } else {
                profiles.remove("a");
            }
            if child == Some("constructor") {
                facts["windowEffects"][0][4] = json!(["DialogSetPositionRelative", "UnknownCall"]);
            }
            assert!(relative_hosts(&facts, &[], &links, &mut profiles)
                .unwrap()
                .is_empty());
            assert!(!profiles.contains_key("anchor"));
        }
    }
}
