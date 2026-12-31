//! Join the placement journal to the constant visual replay table. A
//! literal lookup is an alias unless both the writer and replay are known.
use super::{once, positive, Ids, Words};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Opacity {
    // Placement -> registry key and permitted token/message pairs.
    rows: BTreeMap<i32, (String, BTreeMap<String, String>)>,
}

fn hex(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

fn amount(s: &str) -> bool {
    if matches!(s, "-" | "0" | "1") {
        return true;
    }
    let Some((whole, part)) = s.split_once('.') else {
        return false;
    };
    (1..=6).contains(&part.len())
        && match whole {
            "0" => part.bytes().all(|c| c.is_ascii_digit()),
            "1" => part.bytes().all(|c| c == b'0'),
            _ => false,
        }
}

fn unquote(word: &str) -> Option<&str> {
    word.strip_prefix('"')?.strip_suffix('"')
}

impl Opacity {
    fn insert(&mut self, id: i32, key: &str, token: &str, value: &str) -> Option<()> {
        if !hex(key)
            || !hex(token)
            || !amount(value)
            || self
                .rows
                .iter()
                .any(|(n, (k, t))| *n != id && (k == key || t.contains_key(token)))
        {
            return None;
        }
        let (channel, tokens) = self
            .rows
            .entry(id)
            .or_insert_with(|| (key.to_owned(), BTreeMap::new()));
        if channel != key
            || tokens
                .insert(token.to_owned(), value.to_owned())
                .is_some_and(|prev| prev != value)
        {
            return None;
        }
        Some(())
    }

    pub(super) fn observe(&mut self, w: Words, at: usize, id: i32) -> Option<usize> {
        let start = at.checked_sub(4)?;
        let &["ActorSend", "(", "ActorFromDoodad", "(", "DoodadFromId", "(", _, ")", ")", ",", raw, ")", ";", "UMSX_Observe", "(", channel, ",", token, ")", ";"] =
            w.get(start..start + 20)?
        else {
            return None;
        };
        if !matches!(*w.get(start.checked_sub(1)?)?, "{" | "}" | ";") {
            return None;
        }
        let msg = unquote(raw)?;
        let value = if msg == "SetOpacity" {
            "-"
        } else {
            msg.strip_prefix("SetOpacity ")?
        };
        if value == "-" && msg != "SetOpacity" {
            return None;
        }
        self.insert(id, unquote(channel)?, unquote(token)?, value)?;
        Some(start)
    }

    // Every constructor of an affected ID must establish an observed
    // value immediately. A later branch or wait is not an initializer.
    pub(super) fn complete(
        &self,
        writers: &BTreeSet<(i32, usize)>,
        calls: &[(i32, usize)],
    ) -> Option<()> {
        calls
            .iter()
            .all(|&(id, next)| !self.rows.contains_key(&id) || writers.contains(&(id, next)))
            .then_some(())
    }

    pub(super) fn suffix(&self) -> String {
        let mut data = Vec::new();
        for (id, (key, tokens)) in &self.rows {
            for (token, value) in tokens {
                data.push(format!("{id}:{key}:{token}:{value}"));
            }
        }
        if data.is_empty() {
            String::new()
        } else {
            format!("\t{}", data.join(","))
        }
    }

    pub(super) fn parse(extra: &[&str], ids: &Ids) -> Option<Self> {
        let mut result = Self::default();
        if extra.is_empty() {
            return Some(result);
        }
        let &[raw] = extra else {
            return None;
        };
        for row in raw.split(',') {
            let parts = row.split(':').collect::<Vec<_>>();
            let &[site, key, token, value] = parts.as_slice() else {
                return None;
            };
            let id = positive(site)?;
            if !ids.contains(&id) {
                return None;
            }
            result.insert(id, key, token, value)?;
        }
        (result.suffix().strip_prefix('\t') == Some(raw)).then_some(result)
    }

    pub(super) fn emit(&self, name: &str, namespace: &str, cases: &mut Vec<String>) -> String {
        if self.rows.is_empty() {
            return String::new();
        }
        let helper = format!("UMSF55_Opacity{name}");
        let mut rules = Vec::new();
        for (id, (key, tokens)) in &self.rows {
            cases.push(format!(r#"            if (journal=="UMS.DD47.{namespace}.{id}" && !{helper}(phase,journal)) {{ return false; }}"#));
            let matches = tokens
                .keys()
                .map(|t| format!(r#"token=="{t}""#))
                .collect::<Vec<_>>()
                .join(" || ");
            rules.push(format!(r#"        if (journal=="UMS.DD47.{namespace}.{id}") {{ channel="{key}"; allowed=({matches}); }}"#));
        }
        let check = galaxy!("DoodadOpacity55")
            .replace("@name", &helper)
            .replace("@rules", &rules.join("\n"));
        format!("{check}\n")
    }

    // Only ignore aliases inside the precise replay dispatch arm. Other
    // reads in the same function must still invalidate the proof.
    pub(super) fn replay(&self, w: Words, pairs: &[usize]) -> Result<Vec<Range<usize>>, String> {
        if self.rows.is_empty() {
            return Ok(Vec::new());
        }
        let def = once(w, "bool UMSX_Repaint(bool testConds,bool runActions) {")?;
        let head = once(
            w,
            "n=UMSX_LoadPresentation(); while(i<n) { key=UMSX_Read(i); matched=false;",
        )?;
        let end = once(w, "UMSX_Result(matched); i+=1; } return true; }")?;
        if head.start < def.end || head.end > end.start || pairs[def.end - 1] != end.end - 1 {
            return Err("Missing opacity replay loop".into());
        }
        once(w, "UMSX_SavePresentation();")?;
        once(w, r#"UMSX_Bind(17,TriggerCreate("UMSX_Repaint"));"#)?;
        let mut skips = Vec::new();
        for (id, (_, tokens)) in &self.rows {
            for (token, value) in tokens {
                let suffix = if value == "-" {
                    String::new()
                } else {
                    format!(" {value}")
                };
                let arm = once(
                    w,
                    &format!(
                        r#"if(key=="{token}") {{ ActorSend(ActorFromDoodad(DoodadFromId({id})), "SetOpacity{suffix}"); matched=true; }}"#
                    ),
                )?;
                if arm.start < head.end || arm.end > end.start {
                    return Err("Misplaced opacity replay".into());
                }
                skips.push(arm);
            }
        }
        Ok(skips)
    }
}
