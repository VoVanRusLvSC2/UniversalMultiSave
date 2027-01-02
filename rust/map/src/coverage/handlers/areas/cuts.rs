//! Exclusions on a placed region mutate every other RegionFromId alias.
//! Only rewrite a closed set of direct consumers, including lowered workers.
use super::Field;
use std::collections::{BTreeMap, BTreeSet};
use ums_galaxy::{calls::Syntax, keys::binding_key, source::ScalarText, Kind};

#[derive(Default, Debug, PartialEq)]
struct Trace {
    id: i32,
    radius: String,
    reads: BTreeMap<&'static str, usize>,
}
pub(in super::super) struct Cuts {
    pub id: i32,
    pub radius: String,
    pub lookups: usize,
}
struct Use {
    trace: Trace,
    declaration: usize,
    edits: Vec<(usize, usize, String)>,
}

fn inspect(tree: &Syntax<'_>, path: &str, placed: &[i32], lowered: bool) -> Option<Use> {
    let ts = &tree.items;
    let at = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut trace = Trace::default();
    let mut declaration = None;
    let mut writer = None;
    let mut depth = 0;
    for (i, t) in ts.iter().enumerate() {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            "RegionFromName" => return None,
            "RegionFromId"
                if at(i + 1) != "("
                    || at(i + 3) != ")"
                    || at(i + 2).parse::<i32>().ok()?.to_string() != at(i + 2) =>
            {
                return None
            }
            _ => {}
        }
        if t.text != path {
            continue;
        }
        if i == 0 {
            return None;
        }
        if depth == 0 && at(i - 1) == "region" && at(i + 1) == ";" {
            if declaration.replace(ts[i - 1].start).is_some() {
                return None;
            }
        } else if at(i + 1) == "=" {
            if !matches!(at(i - 1), "{" | ";" | "}")
                || at(i + 2) != "RegionFromId"
                || at(i + 6) != ";"
                || writer.replace(i + 2).is_some()
            {
                return None;
            }
            trace.id = at(i + 4).parse().ok()?;
        }
    }
    let declaration = declaration?;
    let writer = writer?;
    if trace.id <= 0 || !placed.contains(&trace.id) {
        return None;
    }
    let mut reads = BTreeMap::new();
    let mut edits = vec![];
    let key = binding_key(path, "region");
    let mut cut = None;
    for call in tree.calls("") {
        let (reader, arg) = match (call.name, call.spans.len()) {
            ("RegionRandomPoint", 1) => ("random", 0),
            ("libNtve_gf_UnitInRegion", 2) => ("contains", 1),
            ("UnitGroup", 5) => ("group", 2),
            ("CameraSetBounds", 3) if !lowered => ("camera", 1),
            ("UMS49_CameraSetBounds", 3) if lowered => ("camera", 1),
            ("RegionAddCircle", 4) if at(call.index + 2) == path => {
                let i = call.index;
                let last = call.after - 2;
                if cut.replace(i + 2).is_some()
                    || i == 0
                    || !matches!(at(i - 1), "{" | ";" | "}")
                    || at(call.after) != ";"
                    || at(i + 3) != ","
                    || at(i + 4) != "false"
                    || at(i + 5) != ","
                    || at(last - 1) != ","
                    || ts[last].kind != Kind::Number
                    || !at(last).contains('.')
                {
                    return None;
                }
                trace.radius = at(last).into();
                edits.push((call.start, ts[i].end, format!("UMSF52_Cut{key}")));
                continue;
            }
            _ => continue,
        };
        reads.insert(call.spans[arg], reader);
    }
    let cut = cut?;
    // The visibility registry indexes the pristine placements. Its generated
    // conversion functions must never publish a mutable gameplay copy.
    let mut registry = None;
    for (i, t) in ts.iter().enumerate() {
        if t.text == "{" {
            if depth == 0 && lowered && i >= 6 && at(i - 1) == ")" && at(i - 4) == "(" {
                registry = match (at(i - 6), at(i - 5), at(i - 3), at(i - 2)) {
                    ("int", "UMSR47_Recipe", "region", "area") => Some(true),
                    ("region", "UMSR47_Placed", "int", "recipe") => Some(false),
                    _ => None,
                };
            }
            depth += 1;
        } else if t.text == "}" {
            depth -= 1;
            if depth == 0 {
                registry = None;
            }
        }
        if matches!(
            t.text,
            "RegionRandomPoint"
                | "libNtve_gf_UnitInRegion"
                | "UnitGroup"
                | "CameraSetBounds"
                | "RegionAddCircle"
                | "RegionFromId"
                | "RegionAddRegion"
                | "RegionEmpty"
        ) && i > 0
            && ts[i - 1].kind == Kind::Name
            && at(i - 1) != "return"
        {
            return None;
        }
        let span = if t.text == "RegionFromId" && at(i + 2).parse::<i32>().ok()? == trace.id {
            if let Some(reverse) = registry {
                if (reverse
                    && i >= 4
                    && at(i - 4) == "if"
                    && at(i - 3) == "("
                    && at(i - 2) == "area"
                    && at(i - 1) == "=="
                    && at(i + 4) == ")")
                    || (!reverse && at(i - 1) == "return" && at(i + 4) == ";")
                {
                    continue;
                }
                return None;
            }
            if t.start < declaration {
                return None;
            }
            edits.push((t.start, t.end, format!("UMSF52_Get{key}")));
            if i == writer {
                continue;
            }
            (t.start, ts[i + 3].end)
        } else if t.text == path && i != cut && i + 2 != writer && ts[i - 1].start != declaration {
            (t.start, t.end)
        } else {
            continue;
        };
        *trace.reads.entry(*reads.get(&span)?).or_default() += 1;
    }
    Some(Use {
        trace,
        declaration,
        edits,
    })
}

pub(in super::super) fn bind(
    fields: &[Field],
    placed: &[i32],
    original: &str,
    code: &mut String,
    runtime: &mut String,
    includes: &[(String, String)],
) -> BTreeMap<String, Cuts> {
    let mut result = BTreeMap::new();
    if !original.contains("RegionAddCircle")
        || original.contains("UMSF52_")
        || original.contains("umsf52")
        || original.contains("UMS49_CameraSetBounds")
        || original.contains("UMSR47_Recipe")
        || original.contains("UMSR47_Placed")
        || includes
            .iter()
            .any(|(_, s)| s.contains("RegionFrom") || s.contains("RegionAddCircle"))
    {
        return result;
    }
    let joined = format!("{code}\n{runtime}");
    let Ok(before) = Syntax::parse(original) else {
        return result;
    };
    let Ok(after) = Syntax::parse(&joined) else {
        return result;
    };
    let split = code.chars().count();
    let mut edits = vec![];
    let mut keys = BTreeSet::new();
    for field in fields {
        let path = &field.path;
        if field.kind != "region"
            || !field.axes.is_empty()
            || path.contains('.')
            || includes.iter().any(|(_, s)| s.contains(path))
        {
            continue;
        }
        let Some(a) = inspect(&before, path, placed, false) else {
            continue;
        };
        let Some(b) = inspect(&after, path, placed, true) else {
            continue;
        };
        if a.trace != b.trace || a.edits.len() != b.edits.len() || b.declaration >= split {
            continue;
        }
        let key = binding_key(path, "region");
        if !keys.insert(key.clone()) {
            return Default::default();
        }
        let header=format!("region UMSF52_Get{key}(int id);\nvoid UMSF52_Cut{key}(region area,bool positive,point center,fixed radius);\n");
        edits.push((b.declaration, b.declaration, header));
        result.insert(
            path.clone(),
            Cuts {
                id: b.trace.id,
                radius: b.trace.radius,
                lookups: b.edits.len() - 1,
            },
        );
        edits.extend(b.edits);
    }
    if edits.is_empty() {
        return result;
    }
    edits.sort_unstable();
    let text = ScalarText::new(&joined);
    let mut boundary = split;
    let mut end = 0;
    let mut out = String::new();
    for (start, stop, replacement) in edits {
        if start < end {
            return Default::default();
        }
        out.push_str(text.slice(end, start));
        out.push_str(&replacement);
        if start < split {
            boundary = boundary + replacement.chars().count() - (stop - start)
        }
        end = stop;
    }
    out.push_str(text.slice(end, joined.chars().count()));
    let updated = ScalarText::new(&out);
    *code = updated.slice(0, boundary).to_string();
    *runtime = updated.slice(boundary + 1, out.chars().count()).to_string();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE:&str="region zone; void populate(){zone=RegionFromId(7); RegionAddCircle(zone,false,UnitGetPosition(u),3.0); Read(RegionRandomPoint(zone)); if(libNtve_gf_UnitInRegion(u,RegionFromId(7))){Do();}}";
    #[test]
    fn only_a_closed_region_can_be_copied() {
        let test = |src: &str, lowered: &str| {
            let field = Field {
                kind: "region".into(),
                path: "zone".into(),
                axes: vec![],
            };
            let mut script = lowered.to_string();
            let mut runtime = String::new();
            let result = bind(&[field], &[7], src, &mut script, &mut runtime, &[]);
            if result.is_empty() {
                assert_eq!(script, lowered)
            } else {
                assert!(!script.contains("RegionFromId"));
                assert_eq!(result["zone"].lookups, 2)
            }
            result.len()
        };
        assert_eq!(test(SAMPLE, SAMPLE), 1);
        for bad in [
            SAMPLE.replace("false", "true"),
            SAMPLE.replace("3.0", "radius"),
            SAMPLE.replace("RegionRandomPoint", "Publish"),
            SAMPLE.replace("Id(7)", "Id(8)"),
            format!("{SAMPLE} void leak(){{Share(RegionFromId(7));}}"),
            format!("{SAMPLE} void leak(){{Share(RegionFromId(n));}}"),
            format!("{SAMPLE} void leak(){{zone=null;}}"),
        ] {
            assert_eq!(test(&bad, &bad), 0, "{bad}");
            assert_eq!(test(SAMPLE, &bad), 0);
        }
        assert_eq!(test(SAMPLE, &SAMPLE.replace("3.0", "4.0")), 0);
    }
}
