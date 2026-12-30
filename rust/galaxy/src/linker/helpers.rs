//! Check calls in the generated namespace against bodies in the actual game
//! script. A prototype or an unreachable file cannot supply an implementation.
use crate::calls::Syntax;
use std::collections::BTreeMap;

fn reserved(name: &str) -> bool {
    name.strip_prefix("UMS")
        .and_then(|s| s.split_once('_'))
        .is_some_and(|(family, _)| {
            family
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

#[derive(Default)]
struct Function {
    body: Option<(usize, usize, usize)>,
    uses: BTreeMap<usize, (usize, usize)>,
}

pub fn verify_helpers<'s>(
    sources: impl IntoIterator<Item = (String, &'s str)>,
) -> Result<(), String> {
    let mut files = Vec::new();
    let mut table = BTreeMap::<_, Function>::new();
    for (file, (path, code)) in sources.into_iter().enumerate() {
        let tree = Syntax::parse(code).map_err(|e| format!("{path}: {e}"))?;
        files.push(path);
        let generated = tree.calls("UMS").filter(|c| reserved(c.name));
        for site in generated.chain(tree.calls("libA55E0401_")) {
            let item = table.entry(site.name).or_default();
            let arity = site.spans.len();
            if tree.items.get(site.after).is_some_and(|t| t.text == "{") {
                if let Some((_, other, line)) = item.body.replace((arity, file, site.line)) {
                    return Err(format!(
                        "{}:{}: duplicate body for {} (first at {}:{line})",
                        files[file], site.line, site.name, files[other]
                    ));
                }
            } else {
                item.uses.entry(arity).or_insert((file, site.line));
            }
        }
    }
    let mut errors = Vec::new();
    for (name, f) in table {
        for (used, (file, line)) in f.uses {
            let message = match f.body {
                Some((params, _, _)) if params == used => continue,
                Some((params, _, _)) => format!("{name} expects {params} arguments, found {used}"),
                None => format!("missing implementation for {name}"),
            };
            errors.push(format!("{}:{line}: {message}", files[file]));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(main: &str, lib: &str) -> Result<(), String> {
        verify_helpers([("main".into(), main), ("lib".into(), lib)])
    }
    #[test]
    fn nested_calls_link_in_both_directions() {
        check(
            "int UMS_A(int a,int b){return b;} void Start(){UMSW_Run2(UMS_A(1,2));}",
            "void UMSW_Run2(int n){UMS_A(n,F(n,0));}",
        )
        .unwrap();
    }
    #[test]
    fn prototypes_comments_and_literals_do_not_define_helpers() {
        let e = check(
            "void UMSF50_A();\nvoid Start(){UMSF50_A(); UMSX_B();}",
            "// void UMSF50_A(){}\nstring note=\"void UMSX_B(){}\";",
        )
        .unwrap_err();
        assert!(e.contains("UMSF50_A") && e.contains("main:2: missing implementation for UMSX_B"));
    }
    #[test]
    fn incompatible_or_ambiguous_runtime_fails() {
        let lib = "void UMSX_Clock(int n){}";
        assert!(check("void Run(){UMSX_Clock();}", lib)
            .unwrap_err()
            .contains("expects 1"));
        assert!(check(lib, lib).unwrap_err().contains("duplicate body"));
        assert!(check("void F(){libA55E0401_gf_GuiGet(k);}", "").is_err());
        check("void F(){UMSUser_Callback();}", "").unwrap();
    }
}
