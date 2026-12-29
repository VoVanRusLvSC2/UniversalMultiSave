//! One validated sequence for both paths. The original handler pins each
//! newly created child. Replay rebuilds the same prefix before applying
//! frame-local properties, then publishes the owner for companion workers.
use super::{render, retire, TEMPLATES};
use crate::keys::binding_key;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type Pin = (usize, String, String);
type Site = (usize, usize, usize, String);
type Read = (Site, usize, usize, String, String);
type Claim = (usize, String, String, usize, String, usize);
type Local = (usize, String, usize, String, usize);

pub struct Sequence {
    key: String,
    claim: String,
    owns: bool,
    ops: Vec<(usize, String)>,
    locals: BTreeSet<String>,
    binding: Option<(usize, String)>,
    pins: Vec<Pin>,
    reads: Vec<Read>,
    claims: Vec<Claim>,
    local: Vec<Local>,
    private: Vec<Site>,
    pub audiences: Vec<String>,
    pub samples: BTreeSet<String>,
    anonymous: BTreeSet<String>,
}

/// Edits refer to the unchanged top-level statement indices. Nested branches
/// and wait nodes are opaque, and cannot be mistaken for a constructor.
#[derive(Default)]
pub struct Edits {
    pub replacements: BTreeMap<usize, String>,
    pub insertions: BTreeMap<usize, String>,
    pub declarations: Vec<String>,
}

impl Sequence {
    pub fn parse(mut row: Value) -> Result<Self, String> {
        macro_rules! field {
            ($id:literal) => {
                serde_json::from_value(row[$id].take())
                    .map_err(|e| format!("Invalid sequence {}: {e}", $id))?
            };
        }
        if !row.is_object() {
            return Err("Expected a sequence record".into());
        }
        let plan = Self {
            key: field!("key"),
            claim: field!("claim"),
            owns: field!("owns"),
            ops: field!("ops"),
            locals: field!("locals"),
            binding: field!("binding"),
            pins: field!("pins"),
            reads: field!("cursorReads"),
            claims: field!("claimedItems"),
            local: field!("localItems"),
            private: field!("anonymousItems"),
            audiences: field!("audiences"),
            samples: BTreeSet::new(),
            anonymous: BTreeSet::new(),
        };
        if plan.key.is_empty()
            || plan.ops.is_empty()
            || plan.ops[0].0 == 0
            || plan.ops.windows(2).any(|p| p[0].0 > p[1].0)
        {
            return Err("Invalid sequence operation order".into());
        }
        Ok(plan)
    }

    pub fn claims(&self) -> Vec<(usize, String)> {
        self.claims
            .iter()
            .map(|(step, _, addr, ..)| (*step, addr.clone()))
            .collect()
    }

    fn pin(&self, n: usize, child: &str) -> String {
        let mut result = String::new();
        if self.anonymous.contains(child) {
            result = render("local", &[("child", child)]) + " ";
        }
        result + &render("pin", &[("n", &n.to_string()), ("child", child)])
    }

    pub fn bind(
        mut self,
        tree: &[Option<String>],
        data: &[(String, String)],
        source: &str,
    ) -> Result<(Self, Edits), String> {
        let mut edits = Edits::default();
        let mut addresses = HashSet::new();
        for (_, _, addr, ..) in &self.claims {
            if !addresses.insert(addr.clone()) {
                return Err("Duplicate sequence key".into());
            }
        }
        let at = |i: usize| tree.get(i).and_then(Option::as_ref);
        for (phase, child, i, stmt, op) in std::mem::take(&mut self.local) {
            if !data
                .iter()
                .any(|(kind, name)| kind == "int" && name == &child)
            {
                continue;
            }
            let entry = self
                .ops
                .get_mut(op)
                .filter(|(p, s)| *p == phase && s == &stmt && at(i) == Some(s))
                .ok_or("Sequence local moved after analysis")?;
            let addr = format!("\"{}\"", binding_key(&child, "Control"));
            if !addresses.insert(addr.clone()) {
                return Err("Duplicate sequence local key".into());
            }
            let capture = render("local", &[("child", &child)]);
            edits.replacements.insert(i, capture.clone());
            entry.1 = capture.clone();
            self.samples.insert(child.clone());
            self.claims.push((phase, child, addr, i, capture, op));
        }
        for (phase, i, op, stmt) in std::mem::take(&mut self.private) {
            if at(i) != Some(&stmt) || self.ops.get(op).map(|p| p.0) != Some(phase) {
                return Err("Anonymous sequence child moved after analysis".into());
            }
            let child = format!("lv_umsSequence50_{op}");
            if source.contains(&child) {
                return Err("Reserved anonymous sequence local already in use".into());
            }
            let addr = format!("\"{}\"", binding_key(&child, "Control"));
            if !addresses.insert(addr.clone()) {
                return Err("Duplicate anonymous sequence key".into());
            }
            self.samples.insert(child.clone());
            self.anonymous.insert(child.clone());
            self.claims.push((phase, child, addr, i, stmt, op));
        }
        if self.claims.is_empty() && self.pins.is_empty() && self.reads.is_empty() {
            return Ok((self, edits));
        }
        if self.binding.is_none() && (self.owns || !self.pins.is_empty()) {
            return Err("missing sequence owner publication".into());
        }
        if let Some((i, stmt)) = &self.binding {
            if at(*i) != Some(stmt) {
                return Err("Sequence parent changed after analysis".into());
            }
        }
        let mut captures = BTreeSet::new();
        for ((_, make, _, ctor), i, op, old, replacement) in &self.reads {
            if at(*make) != Some(ctor) || at(*i) != Some(old) || *op >= self.ops.len() {
                return Err("Sequence cursor changed after analysis".into());
            }
            captures.insert(*make);
            edits.replacements.insert(*i, replacement.clone());
        }
        for (i, old, replacement) in &self.pins {
            if at(*i) != Some(old) {
                return Err("panel statements changed after ownership analysis".into());
            }
            edits.replacements.insert(*i, replacement.clone());
        }
        if !self.claims.is_empty() && source.contains("uwPinnedChild50") {
            return Err("reserved sequence child local already in use".into());
        }
        let mut ops = HashSet::new();
        for (n, (phase, child, _, i, stmt, op)) in self.claims.iter().enumerate() {
            // A late anonymous constructor may also have its parent rewritten.
            // Its claim still points to the original Recovery statement.
            let original = if self.anonymous.contains(child) {
                at(*i)
            } else {
                edits.replacements.get(i).or_else(|| at(*i))
            };
            if original != Some(stmt)
                || self.ops.get(*op).map(|p| p.0) != Some(*phase)
                || !ops.insert(*op)
                || edits.insertions.insert(*i, self.pin(n, child)).is_some()
            {
                return Err("sequence child changed after ownership analysis".into());
            }
            let stamp = render("stamp", &[("n", &n.to_string())]);
            edits.declarations.extend(stamp.lines().map(String::from));
            if self.anonymous.contains(child) {
                edits
                    .declarations
                    .push(render("anonymous", &[("child", child)]));
            }
        }
        if !self.pins.is_empty() {
            if source.contains("uwSequenceOwner48") {
                return Err("reserved panel local already in use".into());
            }
            edits.declarations.push(TEMPLATES["owner"].into());
            let index = self.binding.as_ref().ok_or("Missing panel owner")?.0;
            edits
                .insertions
                .insert(index, render("ownerCapture", &[("key", &self.key)]));
        }
        if !self.reads.is_empty() {
            if source.contains("uwSequenceItem50") {
                return Err("reserved control local already in use".into());
            }
            edits.declarations.push(TEMPLATES["cursor"].into());
            for i in captures {
                edits
                    .insertions
                    .entry(i)
                    .or_default()
                    .insert_str(0, TEMPLATES["cursorCapture"]);
            }
        }
        Ok((self, edits))
    }

    pub fn replay(&self, fields: &HashMap<String, String>) -> Vec<String> {
        let owner = [("key", self.key.as_str())];
        let mut lines = if self.owns {
            vec![TEMPLATES["primary"].into(), retire(&self.key, &self.claim)]
        } else {
            vec![render("companion", &owner)]
        };
        let mut phase = 0;
        let captures: HashSet<_> = self.reads.iter().map(|(site, ..)| site.2).collect();
        let replacements: HashMap<_, _> = self
            .reads
            .iter()
            .map(|(_, _, op, _, new)| (*op, new))
            .collect();
        let pins: HashMap<_, _> = self
            .claims
            .iter()
            .enumerate()
            .map(|(n, (_, child, _, _, _, op))| (*op, self.pin(n, child)))
            .collect();
        for (op, (step, stmt)) in self.ops.iter().enumerate() {
            if phase != *step {
                if phase > 0 {
                    lines.push("}".into())
                }
                lines.push(render("step", &[("step", &step.to_string())]));
                phase = *step;
            }
            let text = replacements.get(&op).copied().unwrap_or(stmt);
            lines.push(format!("    {text}"));
            // Capture the engine cursor before any stamp helper can replace it.
            if captures.contains(&op) {
                lines.push(format!("    {}", TEMPLATES["cursorCapture"]))
            }
            if let Some(pin) = pins.get(&op) {
                lines.push(format!("    {pin}"))
            }
        }
        lines.push("}".into());
        for (i, (step, child, address, ..)) in self.claims.iter().enumerate() {
            let resume = if self.samples.contains(child) {
                "UMSW_ResumeLocal50"
            } else {
                "UMSW_ResumeFade50"
            };
            lines.push(render(
                "resume",
                &[
                    ("step", &step.to_string()),
                    ("child", child),
                    ("key", &self.key),
                    ("address", address),
                    ("n", &i.to_string()),
                    ("resume", resume),
                ],
            ));
        }
        for local in &self.locals {
            if let Some(cell) = fields.get(local) {
                lines.push(render("spill", &[("local", local), ("cell", cell)]));
            }
        }
        if self.owns {
            if !self.pins.is_empty() {
                lines.push(render("ownerCapture", &owner))
            }
            lines.push(render("publish", &owner));
        } else {
            lines.push("}".into())
        }
        lines
    }
}
