//! Prove ownership of an individual registration. A handler can only be
//! replaced if the rest of the map still has a single permanent creator
//! after we remove exactly the registration statement from the Recovery AST.
use super::{ownership::Inventory, Names};
use crate::{inventory::readers::Shape, positions::Positions, source::ScalarText};

pub const EVENT: &str = "TriggerAddEventUnitRegion";
const ADD: &str = "RegionAddRegion/2/0";
const REGISTER: &str = "TriggerAddEventUnitRegion/4/2";

#[derive(Clone, Copy)]
pub enum Kind {
    Local,
    Union,
}

impl Inventory {
    pub fn union_reads(&self, (path, form, needs): &Shape) -> Option<Names> {
        if path.contains('[')
            || !self.has_recipe(path)
            || !self.scalar_is(path, "region")
            || !matches!(form.as_str(), "RegionRect" | "RegionCircle")
        {
            return None;
        }
        let mut reads: Names = needs.iter().cloned().collect();
        (reads.remove(ADD) && reads.remove(REGISTER)).then_some(reads)
    }

    pub fn isolated(&self, kind: Kind, key: &str, handler: &str, others: &[&str]) -> bool {
        if !self.scalar_is(handler, "trigger") {
            return false;
        }
        let terms = match kind {
            Kind::Local if self.scalar_is(key, "bool") => [
                key,
                handler,
                "EventUnitRegion",
                "DataTableClear",
                "UMS.eventRegion.",
            ],
            Kind::Union if self.scalar_is(key, "region") => [
                key.split('.').next().unwrap_or(key),
                handler,
                EVENT,
                "RegionAddRegion",
                "EventUnitRegion",
            ],
            _ => return false,
        };
        !others
            .iter()
            .any(|text| terms.iter().any(|term| text.contains(term)))
    }
}

pub struct RegistrationSource<'a> {
    text: &'a str,
    offsets: Positions,
    scalars: ScalarText<'a>,
    length: usize,
}

impl<'a> RegistrationSource<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            offsets: Positions::new(text),
            scalars: ScalarText::new(text),
            length: text.chars().count(),
        }
    }

    pub fn without(&self, start: usize, end: usize, others: &[&str]) -> Option<String> {
        self.excluding(start, end, others, false)
    }

    pub fn without_block(&self, start: usize, end: usize, others: &[&str]) -> Option<String> {
        self.excluding(start, end, others, true)
    }

    fn excluding(&self, start: usize, end: usize, others: &[&str], block: bool) -> Option<String> {
        let boundary = |offset| {
            let at = self.offsets.scalar(offset);
            // Reject offsets inside a surrogate pair, including at the end of a statement.
            (at <= self.length && self.offsets.scalar(offset.saturating_add(1)) != at).then_some(at)
        };
        let a = boundary(start)?;
        let b = boundary(end)?;
        if a >= b {
            return None;
        }
        let mut rest = self.text[..self.scalars.byte(a)].to_owned();
        if block {
            let original = self.text[self.scalars.byte(a)..self.scalars.byte(b)].trim();
            if !original.starts_with('{') || !original.ends_with('}') {
                return None;
            }
            rest.push_str("{}");
        } else {
            rest.push(';');
        }
        rest.push_str(&self.text[self.scalars.byte(b)..]);
        for source in others {
            rest.push('\n');
            rest.push_str(source);
        }
        Some(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_removal_keeps_both_neighbors_and_rejects_bad_offsets() {
        let src = RegistrationSource::new("// 🚀\nif(b){f();}g();");
        assert_eq!(
            src.without_block(11, 17, &["h();"]).as_deref(),
            Some("// 🚀\nif(b){}g();\nh();")
        );
        assert!(src.without_block(11, 16, &[]).is_none());
        assert!(src.without_block(4, 17, &[]).is_none());
    }
    #[test]
    fn registration_uses_recovery_offsets() {
        let script = RegistrationSource::new("x\u{1f4a1}r();\u{441}");
        assert_eq!(
            script.without(3, 7, &["Lib()"]).unwrap(),
            "x\u{1f4a1};\u{441}\nLib()"
        );
        for (start, end) in [(2, 7), (0, 2), (7, 3), (3, 3), (3, 9)] {
            assert!(script.without(start, end, &[]).is_none());
        }
    }

    #[test]
    fn union_requires_constructor_and_both_actions() {
        use crate::inventory::policy::Field;
        let fields = [("obj.r", "region"), ("once", "bool"), ("t", "trigger")]
            .into_iter()
            .map(|(path, kind)| Field {
                path: path.into(),
                kind: kind.into(),
                axes: vec![],
            })
            .collect();
        let inv = Inventory::new(fields, Names::new(), ["obj.r".to_string()].into());
        let mut shape = ("obj.r".into(), "RegionCircle".into(), vec![ADD.into()]);
        assert!(inv.union_reads(&shape).is_none());
        shape.2.extend([REGISTER.into(), "read/1/0".into()]);
        assert_eq!(
            inv.union_reads(&shape).unwrap(),
            Names::from(["read/1/0".into()])
        );
        shape.1 = "Unknown".into();
        assert!(inv.union_reads(&shape).is_none());
        assert!(inv.isolated(Kind::Union, "obj.r", "t", &[]));
        assert!(!inv.isolated(Kind::Union, "obj.r", "t", &["obj.x"]));
        assert!(inv.isolated(Kind::Local, "once", "t", &[]));
        assert!(!inv.isolated(Kind::Local, "once", "t", &["DataTableClear()"]));
    }
}
