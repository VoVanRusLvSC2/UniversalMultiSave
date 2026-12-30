//! Dynamic registration evidence shared by the pause guard and worker passes.
//! Handle writes, direct calls and event hooks must all refer to the same
//! symbol. A string, comment or another record's member is never a binding.
pub mod local;
use super::{callback::prototypes, entry, gui::Edit, MAX_OWNERS};
use crate::{
    source::ScalarText,
    templates::{fill, sections},
    tokens, Kind, Token,
};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
static PARTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| sections(galaxy!("FrameCallbacks")));
pub type Names = HashSet<String>;

fn stream(source: &str) -> Result<Vec<Token<'_>>, String> {
    tokens(source)
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())
}
// Only a global declaration may initialize the empty handle without
// replacing an existing registration. A later assignment to null is a write.
fn empty_initializer(ts: &[Token<'_>], name: usize) -> bool {
    name > 0
        && ts[name - 1].text == "trigger"
        && ts
            .get(name + 1..name + 4)
            .is_some_and(|tail| tail.iter().map(|t| t.text).eq(["=", "null", ";"]))
}

fn prototype(t: &[Token<'_>], i: usize) -> bool {
    i > 0
        && t[i - 1].text == "bool"
        && t.get(i + 1..i + 9).is_some_and(|s| {
            s[0].text == "("
                && s[1].text == "bool"
                && s[2].kind == Kind::Name
                && s[3].text == ","
                && s[4].text == "bool"
                && s[5].kind == Kind::Name
                && s[6].text == ")"
                && s[7].text == ";"
        })
}

#[derive(Default)]
pub struct Index {
    writes: HashMap<String, usize>,
    direct: HashMap<String, usize>,
    registered: Vec<(String, String)>,
    events: Names,
    delegated: Names,
    reserved: Names,
}
impl Index {
    pub fn scan(source: &str) -> Result<Self, String> {
        let ts = stream(source)?;
        let word = |i: usize| ts.get(i).map_or("", |t| t.text);
        let mut out = Self::default();
        let mut depth = 0usize;
        for (i, t) in ts.iter().enumerate() {
            match t.text {
                "{" => depth += 1,
                "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
            if t.kind != Kind::Name {
                continue;
            }
            let name = t.text;
            if name.starts_with("umsScriptBody_") {
                out.reserved.insert(name.into());
            }
            if i > 0 && word(i - 1) == "." {
                continue;
            }
            if word(i + 1) == "=" && !(depth == 0 && empty_initializer(&ts, i)) {
                *out.writes.entry(name.into()).or_default() += 1;
                if word(i + 2) == "TriggerCreate"
                    && word(i + 3) == "("
                    && word(i + 5) == ")"
                    && ts[i + 4].kind == Kind::String
                {
                    let cb = word(i + 4).trim_matches('"');
                    if !cb.is_empty() && cb.chars().all(crate::word) {
                        out.registered.push((name.into(), cb.into()));
                    }
                }
            }
            if word(i + 1) != "(" || prototype(&ts, i) {
                continue;
            }
            *out.direct.entry(name.into()).or_default() += 1;
            if matches!(word(i + 3), "," | ")") && ts[i + 2].kind == Kind::Name {
                if name.starts_with("TriggerAddEvent") {
                    out.events.insert(word(i + 2).into());
                }
                if name.starts_with("UMS") {
                    out.delegated.insert(word(i + 2).into());
                }
            }
        }
        Ok(out)
    }
    pub fn single_registration(&self, handle: &str, callback: &str) -> bool {
        self.writes.get(handle) == Some(&1)
            && self
                .registered
                .iter()
                .any(|(h, c)| h == handle && c == callback)
    }
    pub fn candidates(&self, handles: &Names) -> Vec<(String, String, usize)> {
        self.registered
            .iter()
            .filter(|(h, _)| {
                handles.contains(h)
                    && self.events.contains(h)
                    && !self.delegated.contains(h)
                    && self.writes.get(h) == Some(&1)
            })
            .map(|(h, n)| (h.clone(), n.clone(), 0))
            .collect()
    }
    pub fn verify(
        &self,
        name: &str,
        handles: &[String],
        registration: (usize, bool, bool),
        declared: &HashMap<String, usize>,
        start: usize,
    ) -> Result<(), String> {
        let (first, private, lazy) = registration;
        if first == 0 || (first - 1).saturating_add(handles.len()) > MAX_OWNERS as usize {
            return Err("no worker IDs left".into());
        }
        if lazy && !private {
            return Err("private trigger escapes into another file".into());
        }
        if !private {
            for handle in handles {
                if self.writes.get(handle) != Some(&1) {
                    return Err("trigger handle can be replaced".into());
                }
                if declared.get(handle).is_none_or(|pos| *pos >= start) {
                    return Err("handle must be declared before its callback".into());
                }
            }
        }
        if self.direct.get(name) != Some(&1) {
            return Err("callback also has direct callers".into());
        }
        Ok(())
    }
    pub fn guard(&self, name: &str, arguments: &str, body: &str) -> Result<Option<String>, String> {
        let Ok((check, run)) = entry::flags("bool", arguments) else {
            return Ok(None);
        };
        if stream(body)?.windows(2).any(|s| {
            s[1].text == "("
                && (s[0].text == "UMSX_Held"
                    || s[0]
                        .text
                        .strip_prefix("UMSW_Run")
                        .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())))
        }) {
            return Ok(None);
        }
        let inner = format!("umsScriptBody_{name}");
        if self.reserved.contains(&inner) {
            return Err(format!("Reserved callback name {inner}"));
        }
        Ok(Some(fill(
            PARTS["guard"],
            &[
                ("name", name),
                ("args", arguments),
                ("inner", &inner),
                ("check", &check),
                ("run", &run),
            ],
        )))
    }
}
pub fn declarations(source: &str) -> Result<HashMap<String, usize>, String> {
    let ts = stream(source)?;
    let mut depth = 0isize;
    let mut result = HashMap::new();
    for (i, row) in ts.windows(3).enumerate() {
        match row[0].text {
            "{" => depth += 1,
            "}" => depth -= 1,
            "trigger"
                if depth == 0
                    && row[1].kind == Kind::Name
                    && (row[2].text == ";" || empty_initializer(&ts, i + 1)) =>
            {
                result.insert(row[1].text.into(), row[0].start);
            }
            _ => {}
        }
    }
    Ok(result)
}
pub fn invokes(body: &str, helpers: &Names) -> Result<bool, String> {
    Ok(!helpers.is_empty()
        && stream(body)?
            .windows(2)
            .any(|w| w[1].text == "(" && helpers.contains(w[0].text)))
}
pub fn dispatch(
    bindings: &[(u32, String)],
    entry: Option<(String, String)>,
    run: &str,
    checks: &str,
) -> (String, String) {
    let mut lines = vec![];
    if entry.is_none() {
        if !checks.is_empty() {
            lines.push(checks.into());
        }
        lines.push(format!("if (!{run}) {{ return true; }}"));
    }
    for (id, handle) in bindings {
        let mut call = match &entry {
            Some((test, action)) => format!("return UMSW_Enter{id}({test},{action});"),
            None => format!("return UMSW_Run{id}();"),
        };
        if bindings.len() > 1 {
            call = format!("if (TriggerGetCurrent()=={handle}) {{ {call} }}");
        }
        lines.push(call);
    }
    if bindings.len() > 1 {
        lines.push("return false;".into());
    }
    let body = format!("\n    {}\n", lines.join("\n    "));
    let head = prototypes(
        &bindings.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        &body,
    );
    (head, body)
}

/// One forward pass over the original Unicode source. No partially applied
/// patch is returned when two GUI nodes claim the same callback.
pub fn patch(source: &str, mut edits: Vec<Edit>) -> Result<String, String> {
    if edits.is_empty() {
        return Ok(source.into());
    }
    edits.sort_by_key(|e| (e.0, e.1));
    let view = ScalarText::new(source);
    let len = source.chars().count();
    let mut cursor = 0;
    let mut out = String::with_capacity(source.len());
    for (start, end, text) in edits {
        if start < cursor || start > end || end > len {
            return Err("overlapping or invalid callback ranges".into());
        }
        out.push_str(view.slice(cursor, start));
        out.push_str(&text);
        cursor = end;
    }
    out.push_str(&source[view.byte(cursor)..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn global_empty_initializer_is_distinct_from_reassignment() {
        let src = r#"trigger h = null; void Init(){ h=TriggerCreate("Pay"); }"#;
        assert!(declarations(src).unwrap().contains_key("h"));
        assert!(Index::scan(src).unwrap().single_registration("h", "Pay"));
        for tail in [
            "void Reset(){h=null;}",
            "void Shadow(){trigger h=null;}",
            "void Again(){h=TriggerCreate(\"Pay\");}",
        ] {
            assert!(!Index::scan(&format!("{src}{tail}"))
                .unwrap()
                .single_registration("h", "Pay"));
        }
    }
    #[test]
    fn guarded_only_when_a_global_owns_the_event() {
        let src = r#"trigger h;
            bool cb(bool x,bool y);
            bool cb(bool x,bool y){return true;}
            void f(){h=TriggerCreate("cb");TriggerAddEventTimer(h,t);o.h=null; Print("UMS(h)");}"#;
        let handles = Names::from(["h".into()]);
        let index = Index::scan(src).unwrap();
        assert_eq!(index.candidates(&handles).len(), 1);
        let verify = |idx: &Index| {
            idx.verify(
                "cb",
                &["h".into()],
                (1, false, false),
                &declarations(src).unwrap(),
                src.find("bool cb").unwrap(),
            )
        };
        verify(&index).unwrap();
        assert!(
            verify(&Index::scan(&format!("{src} void direct(){{ cb(true,true); }}")).unwrap())
                .is_err()
        );
        assert!(Index::scan(&format!("{src} void f2(){{ h=null; }}"))
            .unwrap()
            .candidates(&handles)
            .is_empty());
        assert!(
            Index::scan(&format!("{src} void f3(){{ UMS_Observe(h); }}"))
                .unwrap()
                .candidates(&handles)
                .is_empty()
        );
    }
    #[test]
    fn edits_use_unicode_source_coordinates() {
        assert_eq!(
            patch("⚙️ 🐉!", vec![(3, 4, "ok".into())]).unwrap(),
            "⚙️ ok!"
        );
        assert!(patch("abc", vec![(1, 3, "x".into()), (2, 2, "y".into())]).is_err());
    }
}
