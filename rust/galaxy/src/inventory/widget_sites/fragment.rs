//! Replay only the newly parsed constructor fragment. Source spans from a
//! parent include are invalid once unrelated statements have been stripped.
use super::{address, Claims, Names, Syntax};
use crate::{source::ScalarText, tokens};
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
pub struct Fragment {
    pub required: Vec<String>,
    pub indexed: Names,
    pub borrowed: Names,
    pub bounded: bool,
    pub layered: bool,
}

pub const CREATORS: &[&str] = &[
    "DialogCreate",
    "DialogControlCreate",
    "libNtve_gf_CreateDialogItemButton",
    "libNtve_gf_CreateDialogItemCheckBox",
    "libNtve_gf_CreateDialogItemImage",
    "libNtve_gf_CreateDialogItemLabel",
];

impl Fragment {
    pub fn source(&self, body: &str) -> String {
        let mut text = String::new();
        // Recovery recognizes gv_ names by convention. A handwritten local
        // needs a synthetic declaration only in the analysis translation unit.
        for key in self.required.iter().collect::<BTreeSet<_>>() {
            if !key.starts_with("gv_")
                && key.as_bytes().first().is_some_and(|c| !c.is_ascii_digit())
                && key.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
            {
                text.push_str(&format!("int {key};"));
            }
        }
        format!("{text}void UMSL47_Project() {{{body}\n}}")
    }

    pub fn emit(
        &self,
        code: &str,
        syntax: &Syntax,
        calls: &[(usize, usize, String)],
    ) -> Result<Option<String>, String> {
        if self.required.is_empty() || self.required.len() != syntax.registrations.len() {
            return Ok(None);
        }
        let mut fields = self.required.iter().collect::<Vec<_>>();
        let mut observed = syntax
            .registrations
            .iter()
            .map(|r| &r.0)
            .collect::<Vec<_>>();
        fields.sort_unstable();
        observed.sort_unstable();
        if fields != observed {
            return Ok(None);
        }
        let len = code.chars().count();
        let view = ScalarText::new(code);
        let mut edits = Claims::new();
        for (start, (end, prefix)) in
            syntax.stamps(&self.required.iter().cloned().collect(), &self.indexed)?
        {
            if start >= end || end > len {
                return Err("Invalid projected getter span".into());
            }
            edits.insert(
                start,
                (end, format!("{prefix}UMSL47_{})", view.slice(start, end))),
            );
        }
        let axes: HashMap<_, _> = syntax
            .slots
            .iter()
            .map(|(_, axis, pos)| (*pos, axis))
            .collect();
        for (field, kind, start) in &syntax.registrations {
            if !field.contains('[') || self.indexed.contains(field) {
                continue;
            }
            if kind != "Control" {
                return Ok(None);
            }
            if self.bounded || self.borrowed.contains(field) {
                let rank = field.matches("[]").count();
                let Some(Some(coords)) = axes.get(start).copied() else {
                    return Ok(None);
                };
                if !self.bounded
                    || !(rank == 1 || self.layered && rank == 2)
                    || coords.len() != rank
                {
                    return Ok(None);
                }
                let key = address(field, kind, coords);
                let Some(&end) = syntax.ends.get(start) else {
                    return Ok(None);
                };
                if *start >= end || end > len {
                    return Err("Invalid loop control span".into());
                }
                edits.insert(
                    *start,
                    (
                        end,
                        format!(
                            "UMSL47_Claim({key},true,UMSL47_{})",
                            view.slice(*start, end)
                        ),
                    ),
                );
            } else {
                edits.insert(*start, (*start, "UMSL47_".into()));
            }
        }
        // A failed constructor leaves a stale LastCreated. Guard the whole
        // statement before its first setter and never evaluate it twice.
        let stream = tokens(code)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut before = HashMap::new();
        let mut after = HashMap::new();
        for pair in stream.windows(2) {
            before.insert(pair[1].start, pair[0].text);
            after.insert(pair[0].end, &pair[1]);
        }
        for (start, end, name) in calls {
            if name == "DialogControlFadeTransparency" {
                edits.insert(*start, (start + name.len(), "UMSX_Fade".into()));
            } else if CREATORS.contains(&name.as_str()) {
                let Some(term) = after.get(end) else {
                    return Ok(None);
                };
                let previous = before.get(start).copied();
                if term.text != ";"
                    || !(matches!(previous, Some(";" | "{"))
                        || self.bounded && previous == Some("}"))
                {
                    return Ok(None);
                }
                if *start >= *end || *end > len || !view.slice(*start, *end).starts_with(name) {
                    return Err("Invalid projected constructor".into());
                }
                let call = view.slice(*start, *end);
                edits.insert(*start,(term.end,format!("if ({call}<=0) {{ DataTableSetString(true,\"UMS.VerifyError\",\"Widget constructor failed {}\"); return; }}",self.required[0])));
            } else if name.starts_with("libNtve_gf_CreateDialogItem") {
                return Ok(None);
            }
        }
        let Some(open) = code.chars().position(|c| c == '{') else {
            return Ok(None);
        };
        let mut cursor = open + 1;
        let mut output = String::new();
        for (start, (end, replacement)) in edits {
            // A nested mutation would require re-emitting a full expression.
            // Applying overlapping text replacements can corrupt the script.
            if start < cursor || start > end || end >= len {
                return Ok(None);
            }
            output.push_str(view.slice(cursor, start));
            output.push_str(&replacement);
            cursor = end;
        }
        output.push_str(view.slice(cursor, len - 1));
        Ok(Some(output))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guard_is_before_registration_and_preserves_comments() {
        let query = Fragment {
            required: vec!["window".into()],
            ..Default::default()
        };
        let code = query.source("/*🏁*/DialogCreate(); window=DialogLastCreated();");
        let start = code[..code.find("DialogCreate").unwrap()].chars().count();
        let getter = code[..code.find("DialogLast").unwrap()].chars().count();
        let mut syntax = Syntax::default();
        syntax
            .registrations
            .push(("window".into(), "Dialog".into(), getter));
        syntax
            .ends
            .insert(getter, getter + "DialogLastCreated()".len());
        syntax.getters.insert(getter, "DialogLastCreated".into());
        let calls = [(start, start + "DialogCreate()".len(), "DialogCreate".into())];
        let body = query.emit(&code, &syntax, &calls).unwrap().unwrap();
        assert!(body.starts_with("/*🏁*/if (DialogCreate()<=0)"));
        assert!(body.contains("return; } window=UMSL47_Claim("));
        assert_eq!(body.matches("DialogCreate()").count(), 1);
        assert!(body.ends_with("UMSL47_DialogLastCreated());\n"));
        assert!(query
            .emit(
                &code,
                &syntax,
                &[(
                    start,
                    start + 1,
                    "libNtve_gf_CreateDialogItemUnknown".into()
                )]
            )
            .unwrap()
            .is_none());
    }
}
