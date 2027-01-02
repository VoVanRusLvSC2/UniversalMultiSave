//! Unwritten record members and a missing placement lookup can leave an
//! invariant null handle. Check both versions before adding transfer code.
use ums_galaxy::{
    calls::Syntax,
    inventory::policy::Field,
    transfer::{Names, Routes},
    Kind,
};

pub(in crate::coverage::handlers) fn vacant<'a>(
    fields: &[Field],
    original: &str,
    emitted: impl IntoIterator<Item = &'a str>,
    placed: &[i32],
) -> (Routes, Names, Names) {
    let mut invalid_calls = Names::new();
    let mut lookups = Names::new();
    let missing_zero =
        !placed.is_empty() && !placed.contains(&0) && original.contains("RegionFromId");
    let mut found: Routes = fields
        .iter()
        .filter(|f| {
            f.kind == "region"
                && f.axes.is_empty()
                && f.path.starts_with("gv_")
                && (f.path.contains('.') || missing_zero)
        })
        .map(|f| (f.path.clone(), "region".into()))
        .collect();
    if found.is_empty() {
        return (found, invalid_calls, lookups);
    }
    let lowered = emitted.into_iter().collect::<Vec<_>>().join("\n");
    for (generated, source) in [(false, original), (true, lowered.as_str())] {
        let Ok(tree) = Syntax::parse(source) else {
            return Default::default();
        };
        // Generated dispatchers return direct calls to native functions.
        // The return keyword is not a type declaring a replacement native.
        let unshadowed = |names: &[&str]| {
            tree.items.windows(2).all(|w| {
                !names.contains(&w[1].text) || w[0].kind != Kind::Name || w[0].text == "return"
            })
        };
        let native = unshadowed(&["RegionAddRegion", "RegionRect"]);
        let wrapper = generated && !original.contains("UMSR47_RegionRect");
        let zero = missing_zero
            && unshadowed(&[
                "RegionFromId",
                "RegionRandomPoint",
                "libNtve_gf_UnitInRegion",
            ]);
        found.retain(|path, _| {
            if !path.contains('.') {
                return zero && missing_lookup(&tree, path);
            }
            read_only(
                &tree,
                path,
                native,
                wrapper && invalid_calls.contains(path),
                &mut invalid_calls,
            )
        });
        if found.is_empty() {
            break;
        }
    }
    invalid_calls.retain(|path| found.contains_key(path));
    lookups.extend(found.keys().filter(|path| !path.contains('.')).cloned());
    (found, invalid_calls, lookups)
}

// Only a single literal lookup of the absent zero ID is covered. No other
// missing ID, computed index, record alias or reader can inherit this rule.
fn missing_lookup(tree: &Syntax<'_>, path: &str) -> bool {
    let ts = &tree.items;
    let at = |i: usize| ts.get(i).map_or("", |t| t.text);
    let (mut depth, mut declared, mut assigned) = (0usize, false, false);
    for (i, t) in ts.iter().enumerate() {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if t.text != path {
            continue;
        }
        if depth == 0
            && !declared
            && i > 0
            && at(i - 1) == "region"
            && at(i + 1) == ";"
            && (i == 1 || matches!(at(i - 2), ";" | "}"))
        {
            declared = true;
        } else if depth > 0
            && !assigned
            && i > 0
            && matches!(at(i - 1), "{" | ";" | "}")
            && ["=", "RegionFromId", "(", "0", ")", ";"]
                .iter()
                .enumerate()
                .all(|(j, s)| at(i + 1 + j) == *s)
        {
            assigned = true;
        } else if i >= 2 && at(i - 2) == "RegionRandomPoint" && at(i - 1) == "(" && at(i + 1) == ")"
        {
            continue;
        } else if i >= 4
            && at(i - 4) == "libNtve_gf_UnitInRegion"
            && at(i - 3) == "("
            && ts[i - 2].kind == Kind::Name
            && at(i - 1) == ","
            && at(i + 1) == ")"
        {
            continue;
        } else {
            return false;
        }
    }
    declared && assigned
}

fn read_only(
    tree: &Syntax<'_>,
    path: &str,
    native: bool,
    wrapper: bool,
    invalid_calls: &mut Names,
) -> bool {
    let Some((root, member)) = path.split_once('.') else {
        return false;
    };
    if member.contains('.') {
        return false;
    }
    let ts = &tree.items;
    let at = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut record = None;
    let mut depth = 0usize;
    for (i, t) in ts.iter().enumerate() {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if t.text != root {
            continue;
        }
        if depth == 0
            && i >= 2
            && matches!(at(i - 2), ";" | "}")
            && at(i - 1).starts_with("gs_")
            && at(i + 1) == ";"
        {
            if record.replace(at(i - 1)).is_some() {
                return false;
            }
            continue;
        }
        // Passing or assigning the whole structure can hide a writer.
        if at(i + 1) != "." || ts.get(i + 2).is_none_or(|t| t.kind != Kind::Name) {
            return false;
        }
        if at(i + 2) != member {
            continue;
        }
        if i >= 2
            && at(i - 1) == "("
            && matches!(
                (at(i - 2), at(i + 3)),
                ("RegionContainsPoint", ",") | ("RegionGetCenter", ")")
            )
        {
            continue;
        }
        // The native consumes a handle by value. A null destination remains
        // null, and SC2 reports a script error. Preserve the call and report
        // the error separately. Never infer a union or manufacture geometry.
        if native
            && i >= 3
            && matches!(at(i - 3), ";" | "{" | "}")
            && at(i - 2) == "RegionAddRegion"
            && at(i - 1) == "("
            && at(i + 3) == ","
            && (at(i + 4) == "RegionRect" || (wrapper && at(i + 4) == "UMSR47_RegionRect"))
            && at(i + 5) == "("
            && [6, 8, 10, 12]
                .into_iter()
                .all(|n| ts.get(i + n).is_some_and(|t| t.kind == Kind::Number))
            && [7, 9, 11].into_iter().all(|n| at(i + n) == ",")
            && at(i + 13) == ")"
            && at(i + 14) == ")"
            && at(i + 15) == ";"
        {
            invalid_calls.insert(path.to_owned());
            continue;
        }
        // Only accept a direct second argument with an inspected by-value
        // definition. In particular, never infer value semantics from a comma.
        if i >= 5
            && matches!(at(i - 5), ";" | "{" | "}")
            && at(i - 4).starts_with("gf_")
            && at(i - 3) == "("
            && ts[i - 2].kind == Kind::Name
            && at(i - 1) == ","
            && at(i + 3) == ")"
            && at(i + 4) == ";"
            && by_value(tree, at(i - 4))
        {
            continue;
        }
        return false;
    }
    let Some(name) = record else {
        return false;
    };
    let mut declarations = ts
        .windows(3)
        .enumerate()
        .filter(|(_, w)| w[0].text == "struct" && w[1].text == name && w[2].text == "{");
    let Some((begin, _)) = declarations.next() else {
        return false;
    };
    if declarations.next().is_some() {
        return false;
    }
    let mut declared = false;
    for i in begin + 3..ts.len() {
        match at(i) {
            "{" => return false,
            "}" => return declared,
            s if s == member => {
                if declared
                    || !matches!(at(i - 2), "{" | ";")
                    || at(i - 1) != "region"
                    || at(i + 1) != ";"
                {
                    return false;
                }
                declared = true;
            }
            _ => {}
        }
    }
    false
}

fn by_value(tree: &Syntax<'_>, name: &str) -> bool {
    let ts = &tree.items;
    let at = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut definition = false;
    for (i, t) in ts.iter().enumerate() {
        if i == 0 || t.text != name || ts[i - 1].kind != Kind::Name {
            continue;
        }
        if at(i - 1) != "void"
            || at(i + 1) != "("
            || at(i + 2) != "unit"
            || at(i + 4) != ","
            || at(i + 5) != "region"
            || at(i + 7) != ")"
            || !matches!(at(i + 8), "{" | ";")
        {
            return false;
        }
        if at(i + 8) == "{" {
            if definition {
                return false;
            }
            definition = true;
        }
    }
    definition
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE:&str="struct gs_R {region lv_a; region lv_b;}; gs_R gv_r; void f(){ RegionGetCenter(gv_r.lv_a); RegionContainsPoint(gv_r.lv_a, p); gv_r.lv_b=make(); }";
    fn accepts(source: &str, lowered: &str) -> bool {
        let fields = [Field {
            path: "gv_r.lv_a".into(),
            kind: "region".into(),
            axes: Default::default(),
        }];
        vacant(&fields, source, [lowered], &[])
            .0
            .contains_key("gv_r.lv_a")
    }
    #[test]
    fn null_region_argument_is_reported_without_hiding_writers() {
        let s =
            format!("{BASE} void g(){{ RegionAddRegion(gv_r.lv_a,RegionRect(1.0,2.0,3.0,4.0)); }}");
        let fields = [Field {
            path: "gv_r.lv_a".into(),
            kind: "region".into(),
            axes: Default::default(),
        }];
        let (absent, warnings, _) = vacant(&fields, &s, [s.as_str()], &[]);
        assert!(absent.contains_key("gv_r.lv_a"));
        assert!(warnings.contains("gv_r.lv_a"));
        let lowered = s.replace("RegionRect(", "UMSR47_RegionRect(");
        assert!(accepts(&s, &lowered));
        assert!(!accepts(&lowered, &lowered));
        assert!(!accepts(BASE, &lowered));
        for extra in [
            "void h(){gv_r.lv_a=make();}",
            "void h(){take(gv_r);}",
            "void RegionAddRegion(region a, region b){}",
            "region RegionRect(int a,int b,int c,int d){return null;}",
        ] {
            let changed = format!("{s} {extra}");
            assert!(!accepts(&s, &changed));
            assert!(!accepts(&changed, &s));
        }
        assert!(!accepts(&s, &s.replace("1.0,", "f(),")));
    }
    #[test]
    fn absent_zero_requires_a_manifest_and_both_lookup_sites() {
        let script="region gv_zone; void Init(){gv_zone=RegionFromId(0);} void Use(){RegionRandomPoint(gv_zone);libNtve_gf_UnitInRegion(u,gv_zone);}";
        let field = Field {
            path: "gv_zone".into(),
            kind: "region".into(),
            axes: vec![],
        };
        let check = |a: &str, b: &str, ids: &[i32]| {
            let (routes, _, lookups) = vacant(std::slice::from_ref(&field), a, [b], ids);
            assert_eq!(routes.contains_key("gv_zone"), lookups.contains("gv_zone"));
            lookups.contains("gv_zone")
        };
        assert!(check(script, script, &[2, 3]));
        let dispatch = format!("{script} region Lookup(){{return RegionFromId(2);}}");
        assert!(check(script, &dispatch, &[2, 3]));
        assert!(check(&dispatch, script, &[2, 3]));
        assert!(!check(
            &dispatch,
            &format!("{dispatch} region RegionFromId(int i){{return null;}}"),
            &[2]
        ));
        assert!(!check(script, script, &[0, 2]));
        assert!(!check(script, script, &[]));
        for bad in [
            script.replace("(0)", "(42)"),
            script.replace("(0)", "(idx)"),
            script.replace("RegionRandomPoint", "Escape"),
            format!("{script} void Again(){{gv_zone=RegionFromId(0);}}"),
            format!("{script} void Other(){{gv_zone=other;}}"),
            format!("{script} region RegionFromId(int i){{return null;}}"),
            format!("{script} void Shadow(region gv_zone){{}}"),
            format!("{script} void Alias(){{region v=gv_zone;}}"),
        ] {
            assert!(!check(script, &bad, &[2]));
            assert!(!check(&bad, script, &[2]));
        }
    }

    #[test]
    fn checks_record_and_both_scripts() {
        assert!(accepts(BASE, BASE));
        for change in [
            "gv_r.lv_a=make();",
            "gv_r=other;",
            "take(gv_r);",
            "RegionAddRegion(gv_r.lv_a,other);",
            "take(gv_r.lv_a);",
            "gs_R gv_r;",
        ] {
            let modified = format!("{BASE} void g(){{ {change} }}");
            assert!(!accepts(BASE, &modified), "{change}");
            assert!(!accepts(&modified, BASE), "{change}");
        }
        assert!(!accepts(
            BASE,
            &BASE.replace("region lv_a", "region[2] lv_a")
        ));
        assert!(!accepts(
            BASE,
            &BASE.replace("gs_R gv_r;", "gs_R gv_r=other;")
        ));
    }

    #[test]
    fn requires_a_defined_value_parameter() {
        let caller = format!("{BASE} void g(){{ gf_use(u,gv_r.lv_a); }}");
        let prototype = " void gf_use(unit u,region r)";
        let body = format!("{caller}{prototype}{{}}");
        assert!(accepts(&body, &body));
        assert!(!accepts(&body, &format!("{caller}{prototype};")));
        assert!(!accepts(&body, &body.replace("region r", "regionref r")));
    }
}
