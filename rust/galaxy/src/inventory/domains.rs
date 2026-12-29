//! Source-wide evidence required before assigning individual storage codecs.
//! Resolve GUI shadowing, timer families and record escapes against the same
//! declaration set used for unit references and trigger subscriptions.
use super::policy::Field;
use crate::transfer::{registry::layout::declaration, Names};

pub fn root(path: &str) -> &str {
    path.split(['[', '.']).next().unwrap_or(path)
}

#[derive(Default)]
pub struct Members {
    pub unused: Names,
    pub escaped: Names,
}

impl Members {
    pub fn unused_handle(&self, path: &str, kind: &str) -> bool {
        if !matches!(kind, "actor" | "region" | "revealer") || !path.contains('.') {
            return false;
        }
        let mut names = path.split('.').enumerate().peekable();
        while let Some((index, part)) = names.next() {
            let name = root(part);
            let mut suffix = &part[name.len()..];
            // Only generated loop variables represent a complete declaration.
            while !suffix.is_empty() {
                let Some((axis, tail)) = suffix.strip_prefix("[i").and_then(|s| s.split_once(']'))
                else {
                    return false;
                };
                if axis.is_empty() || !axis.bytes().all(|b| b.is_ascii_digit()) {
                    return false;
                }
                suffix = tail;
            }
            if !name.starts_with(if index == 0 { "gv_" } else { "lv_" }) {
                return false;
            }
            if names.peek().is_none() {
                return self.unused.contains(name);
            }
            if self.escaped.contains(name) {
                return false;
            }
        }
        false
    }
}

fn timer(path: &str, field: &Field) -> Option<String> {
    let [(_, limit)] = field.axes.as_slice() else {
        return field.axes.is_empty().then(|| path.to_owned());
    };
    let (prefix, suffix) = path.split_once("[i0]")?;
    if suffix.contains("[i0]") {
        return None;
    }
    if !path.contains('.')
        && (!suffix.is_empty()
            || prefix.is_empty()
            || !prefix.chars().all(crate::word)
            || prefix.starts_with(crate::decimal))
    {
        return None;
    }
    Some(format!("{prefix}[{limit}]{suffix}"))
}

#[derive(Default)]
pub struct Domains {
    pub fields: Vec<Field>,
    pub roots: Names,
    pub exports: Names,
    pub units: Names,
    pub unused: Names,
    pub timers: Names,
    pub retiring: Names,
}

impl Domains {
    /// Only the root's author may supply a row. A script definition that
    /// looks like a GUI declaration is still serialized once, by the script.
    pub fn include(&mut self, field: Field, script: bool, shadowed: &Names) -> bool {
        let path = field.path.as_str();
        if script {
            self.exports.insert(path.into());
        } else {
            if shadowed.contains(root(path)) {
                return false;
            }
            if declaration(path).contains("[].") {
                self.roots.insert(path.split('[').next().unwrap().into());
            }
        }
        self.fields.push(field);
        true
    }

    pub fn resolve(
        &mut self,
        members: &Members,
        external: &Names,
        boards: &Names,
        families: &Names,
    ) {
        let check_boards = boards == families && boards.iter().any(|name| name.contains("[]"));
        let mut board_types = Names::new();
        for field in &self.fields {
            let path = field.path.as_str();
            if members.unused_handle(path, &field.kind) {
                self.unused.insert(path.into());
                continue;
            }
            match field.kind.as_str() {
                "unit" if field.axes.is_empty() => {
                    self.units.insert(path.into());
                }
                "timer" if !external.contains(root(path)) => {
                    if let Some(target) = timer(path, field) {
                        self.timers.insert(target);
                    }
                }
                "int" if check_boards => {
                    let ty = declaration(path);
                    if boards.contains(&ty) {
                        board_types.insert(ty);
                        self.retiring.insert(path.into());
                    }
                }
                _ => {}
            }
        }
        // A missing member can leave a stale board with the same numeric ID.
        if board_types != *boards {
            self.retiring.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(path: &str, kind: &str) -> Field {
        Field {
            path: path.into(),
            kind: kind.into(),
            axes: (0..path.matches("[i").count())
                .map(|i| (format!("i{i}"), "6".into()))
                .collect(),
        }
    }
    #[test]
    fn one_author_per_root_and_no_library_clock_aliases() {
        let mut out = Domains::default();
        let hidden = Names::from(["gv_custom".into()]);
        assert!(!out.include(field("gv_custom", "int"), false, &hidden));
        assert!(out.include(field("gv_custom", "unit"), true, &hidden));
        for path in [
            "gv_c[i0].lv_t",
            "gv_t[i0]",
            "lib_t[i0]",
            "gv_t2[i0][i1]",
            "gv_c.lv_deadline",
        ] {
            out.include(field(path, "timer"), false, &hidden);
        }
        out.resolve(
            &Members::default(),
            &Names::from(["lib_t".into()]),
            &Names::new(),
            &Names::new(),
        );
        assert_eq!(
            out.timers,
            Names::from([
                "gv_c[6].lv_t".into(),
                "gv_t[6]".into(),
                "gv_c.lv_deadline".into()
            ])
        );
        assert_eq!(out.units, hidden);
        assert_eq!(out.roots, Names::from(["gv_c".into()]));
    }
    #[test]
    fn escape_at_any_ancestor_invalidates_absence() {
        let mut members = Members::default();
        members.unused.insert("lv_target".into());
        let path = "gv_r[i0].lv_set[i1].lv_target";
        assert!(members.unused_handle(path, "actor"));
        assert!(!members.unused_handle(path, "unit"));
        for name in ["gv_r", "lv_set"] {
            members.escaped = Names::from([name.into()]);
            assert!(!members.unused_handle(path, "actor"));
        }
    }
    #[test]
    fn board_retirement_is_all_or_nothing() {
        let mut out = Domains::default();
        let boards = Names::from(["left[]".into(), "right[]".into()]);
        out.include(field("left[i0]", "int"), true, &Names::new());
        out.resolve(&Members::default(), &Names::new(), &boards, &boards);
        assert!(out.retiring.is_empty());
        out.include(field("right[i0]", "int"), true, &Names::new());
        out.resolve(&Members::default(), &Names::new(), &boards, &boards);
        assert_eq!(out.retiring.len(), 2);
    }
}
