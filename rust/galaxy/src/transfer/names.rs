//! Reserve generated variables without touching strings, member names or
//! protected global expressions. Offsets from the lexer are Unicode scalars.
use super::{Names, Routes};
use crate::{source::ScalarText, tokens, Kind};

fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
}
pub(super) fn copy_local(name: &str) -> bool {
    matches!(name, "k" | "mask" | "p") || numbered(name, "i") || numbered(name, "slot")
}
fn generated(name: &str) -> bool {
    copy_local(name)
        || matches!(
            name,
            "scanCost"
                | "umsPreviousColor47"
                | "umsEmptySound"
                | "umsBranchRepair49"
                | "umsSharedNew47"
        )
        || numbered(name, "umsSiblingRepair49_")
}

pub fn labels(roots: &Names, code: &str) -> Result<Routes, String> {
    let mut names = Routes::new();
    if !roots.iter().any(|name| generated(name)) {
        return Ok(names);
    }
    let mut used = std::collections::HashSet::new();
    for token in tokens(code) {
        let t = token.map_err(|e| e.to_string())?;
        if t.kind == Kind::Name {
            used.insert(t.text);
        }
    }
    for name in roots.iter().filter(|n| generated(n)) {
        let mut fresh = format!("umsLocal_{name}");
        while roots.contains(&fresh) || used.contains(fresh.as_str()) {
            fresh.push('_');
        }
        names.insert(name.clone(), fresh);
    }
    Ok(names)
}

pub fn rename(code: &str, labels: &Routes) -> Result<String, String> {
    if labels.is_empty() {
        return Ok(code.to_owned());
    }
    let text = ScalarText::new(code);
    let mut output = String::with_capacity(code.len());
    let mut last = 0;
    let mut member = false;
    for item in tokens(code) {
        let token = item.map_err(|e| e.to_string())?;
        let start = text.byte(token.start);
        if token.kind == Kind::Name && code[..start].ends_with("@global@") {
            output.push_str(&code[last..start - "@global@".len()]);
            last = start;
        } else if token.kind == Kind::Name && !member {
            if let Some(name) = labels.get(token.text) {
                output.push_str(&code[last..start]);
                output.push_str(name);
                last = text.byte(token.end);
            }
        }
        member = token.text == ".";
    }
    output.push_str(&code[last..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rename_generated_identifiers() {
        let names = labels(
            &Names::from(["k".into(), "i0".into(), "scanCost".into()]),
            "int umsLocal_k;",
        )
        .unwrap();
        let body = r#"k="夜 k i0"; @global@k[i0].k = scanCost; // k"#;
        assert_eq!(
            rename(body, &names).unwrap(),
            r#"umsLocal_k_="夜 k i0"; k[umsLocal_i0].k = umsLocal_scanCost; // k"#
        );
    }
}
