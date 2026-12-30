//! Library workers can have identical wait counts but different side effects.
//! Check the exact callback, worker, adoption and per-player input code against
//! the separately compiled artifact. Token comparison ignores comments only.
use super::{invalid, io, stream, Value};
use std::collections::{BTreeMap, BTreeSet};

type Bodies<'a> = BTreeMap<&'a str, &'a [&'a str]>;

fn index<'a>(words: &'a [&'a str], select: impl Fn(&str) -> bool) -> io::Result<Bodies<'a>> {
    let mut result = BTreeMap::new();
    for (i, part) in words.windows(3).enumerate() {
        if !matches!(part[0], "void" | "bool") || part[2] != "(" || !select(part[1]) {
            continue;
        }
        let Some(close) = words[i + 3..].iter().position(|v| *v == ")") else {
            return Err(invalid("Incomplete library signature"));
        };
        let open = i + 4 + close;
        if words.get(open) != Some(&"{") {
            continue;
        }
        let mut depth = 1;
        let mut end = open + 1;
        while depth > 0 {
            match words.get(end) {
                Some(&"{") => depth += 1,
                Some(&"}") => depth -= 1,
                None => return Err(invalid(format!("Unclosed library definition {}", part[1]))),
                _ => {}
            }
            end += 1;
        }
        if result.insert(part[1], &words[i..end]).is_some() {
            return Err(invalid(format!("Duplicate library definition {}", part[1])));
        }
    }
    Ok(result)
}

fn definitions<'a>(words: &'a [&'a str], names: &BTreeSet<String>) -> io::Result<Bodies<'a>> {
    let result = index(words, |name| names.contains(name))?;
    for name in names {
        if !result.contains_key(name.as_str()) {
            return Err(invalid(format!("Missing library definition {name}")));
        }
    }
    Ok(result)
}

/// Bind each reported constructor to its original handler. The full body
/// includes the local limits, cursor initialization, nested loop headers
/// and any statements capable of changing the number of published cells.
pub(super) fn grid_handlers(data: &Value, packed: &[&str], rows: &[String]) -> io::Result<()> {
    let mut grids = rows
        .iter()
        .filter(|row| row.starts_with("StartupCell52\t"))
        .peekable();
    if grids.peek().is_none() {
        return Ok(());
    }
    let source = data["source"]
        .as_str()
        .ok_or_else(|| invalid("Missing startup grid source"))?;
    // Route known observer calls on the source side only. A changed
    // observer or an extra prefix in the packed script must fail.
    let linked = super::phases::linked(source.trim_start_matches('\u{feff}'))?;
    let words = stream(&linked)?;
    let handlers = index(&words, |_| true)?;
    let mut names = BTreeSet::new();
    for row in grids {
        let fields = row.split('\t').collect::<Vec<_>>();
        let ["StartupCell52", "Control", path, _, _, _, _, _, construction] = fields.as_slice()
        else {
            return Err(invalid("Malformed startup grid receipt"));
        };
        let site = stream(construction)?;
        if site.is_empty() {
            return Err(invalid("Empty startup grid constructor"));
        }
        let mut owners = handlers
            .iter()
            .filter(|(_, body)| body.windows(site.len()).any(|w| w == site));
        let Some((&name, _)) = owners.next() else {
            return Err(invalid(format!(
                "Missing startup grid constructor for {path}"
            )));
        };
        if owners.next().is_some() {
            return Err(invalid(format!(
                "Ambiguous startup grid constructor for {path}"
            )));
        }
        names.insert(name.to_owned());
    }
    let actual = definitions(packed, &names)?;
    for name in names {
        if actual[name.as_str()] != handlers[name.as_str()] {
            return Err(invalid(format!("Startup grid handler differs in {name}")));
        }
    }
    Ok(())
}

#[test]
fn startup_grid_requires_the_original_enclosing_loops() {
    let site = "DialogControlCreate(host,c_triggerControlTypeImage);cells[row][col]=DialogControlLastCreated();";
    let source = format!(
        r#"
        bool Open();
        bool Open(){{
            const int last = 9;
            const int step = 1;
            int row;
            int col;
            row = 2;
            for (; row <= last; row += step) {{
                for (col = 0; col < 7; col += 1) {{ {site} }}
            }}
            return true;
        }}"#
    );
    let data = serde_json::json!({"source": source});
    let rows = [format!("StartupCell52\tControl\tcells[i0][i1]\thost\t0\tc_triggerControlTypeImage\ti0>=2 && i0<=9 && i1>=0 && i1<=6\t10,7\tUMSX_{site}")];
    let packed = source.replace(site, &format!("UMSX_{site}"));
    let check = |code: &str| grid_handlers(&data, &stream(code).unwrap(), &rows);
    check(&packed.replace("last = 9", "last /* bound */ = 9")).unwrap();
    for bad in [
        packed.replace("last = 9", "last = 8"),
        packed.replace("step = 1", "step = 2"),
        packed.replace("row = 2", "row = 1"),
        packed.replace("col < 7", "col <= 7"),
        packed.replace("bool Open(){", "bool Other(){"),
        packed.replace("UMSX_DialogControlCreate", "DialogControlCreate"),
        packed.replace("DialogControlLastCreated", "UMSX_DialogControlLastCreated"),
        packed.replace(
            "UMSX_DialogControlCreate",
            "if (enabled) UMSX_DialogControlCreate",
        ),
        format!("{packed}{packed}"),
    ] {
        assert!(check(&bad).is_err());
    }
    let ambiguous =
        serde_json::json!({"source": format!("{source} {}", source.replace("Open", "Other"))});
    assert!(grid_handlers(&ambiguous, &stream(&packed).unwrap(), &rows).is_err());
}

fn init_calls(body: &[&str]) -> Vec<String> {
    let mut depth: i32 = 0;
    let mut calls = Vec::new();
    for (i, w) in body.windows(4).enumerate() {
        match w[0] {
            "{" => depth += 1,
            "}" => depth -= 1,
            "InitLibs" | "InitGlobals" | "InitTriggers" => calls.push(format!("{depth}:{}", w[0])),
            name if name.starts_with("UMSW_Adopt") && w[1..] == ["(", ")", ";"] => {
                let direct = i > 0 && matches!(body[i - 1], "{" | ";" | "}");
                calls.push(format!("{}:{name}", if direct { depth } else { -1 }))
            }
            _ => {}
        }
    }
    calls
}

pub(super) fn verify(data: &Value, script: &str) -> io::Result<()> {
    let mut names = BTreeSet::new();
    let mut adoptions = BTreeSet::new();
    let mut clicks = false;
    for row in data["notes"]
        .as_array()
        .ok_or_else(|| invalid("Missing worker notes"))?
    {
        let line = row
            .as_str()
            .ok_or_else(|| invalid("Malformed worker note"))?;
        if line.starts_with("LibraryClick\t") {
            clicks = true;
        }
        let Some(detail) = line.strip_prefix("LibraryBinding\ttrigger\t") else {
            continue;
        };
        let id = detail
            .split_once("\towner ")
            .and_then(|(_, v)| v.split_once(','))
            .and_then(|(v, _)| v.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| invalid("Malformed library binding"))?;
        if !adoptions.insert(format!("UMSW_Adopt{id}")) {
            return Err(invalid("Duplicate library binding"));
        }
        names.insert(format!("UMSW_LibraryEntry{id}"));
        names.insert(format!("UMSW_Run{id}"));
    }
    if adoptions.is_empty() {
        if clicks
            || (script.contains("UMSW_Adopt")
                && stream(script.trim_start_matches('\u{feff}'))?
                    .windows(3)
                    .any(|p| p[0] == "void" && p[1].starts_with("UMSW_Adopt") && p[2] == "("))
        {
            return Err(invalid(
                "Library binding missing from the reference inventory",
            ));
        }
        return Ok(());
    }
    names.extend(adoptions.iter().cloned());
    if clicks {
        names.insert("UMSW_Fields".into());
    }
    let text = |key: &str| {
        data[key]
            .as_str()
            .ok_or_else(|| invalid(format!("Missing {key}")))
    };
    let original = stream(text("runtime")?)?;
    let reference = definitions(&original, &names)?;
    let packed = stream(script.trim_start_matches('\u{feff}'))?;
    let actual = definitions(&packed, &names)?;
    for (name, expected) in &reference {
        if actual[name] != *expected {
            return Err(invalid(format!("Library code differs in {name}")));
        }
    }
    // A second call in a refresh helper cannot replace the mapping at startup.
    let startup = BTreeSet::from(["InitMap".to_owned()]);
    let source = stream(text("source")?.trim_start_matches('\u{feff}'))?;
    let expected = init_calls(definitions(&source, &startup)?["InitMap"]);
    let calls = init_calls(definitions(&packed, &startup)?["InitMap"]);
    if calls != expected
        || adoptions.iter().any(|name| {
            let target = format!("1:{name}");
            calls.iter().filter(|s| **s == target).count() != 1
        })
    {
        return Err(invalid(
            "Missing, reordered or conditional startup adoption",
        ));
    }
    Ok(())
}

#[test]
fn matching_wait_counts_do_not_prove_external_binding_integrity() {
    let code="void UMSW_Adopt3(){Bind(h);} bool UMSW_LibraryEntry3(){return UMSW_Run3();} bool UMSW_Run3(){Reward(p);return true;} void UMSW_Fields(){Track(button);}";
    let start = "void InitMap(){InitLibs();UMSW_Adopt3();InitGlobals();}";
    let data = serde_json::json!({"runtime":code,"source":start,"notes":["LibraryBinding\ttrigger\th\towner 3, 1 sites, 1 subscriptions","LibraryClick\t3\th\tbutton"]});
    let script = format!("{code}\n{start}");
    verify(&data, &script).unwrap();
    for changed in [
        script.replace("Reward(p)", "Reward(q)"),
        script.replace("Bind(h)", "Bind(other)"),
        script.replace("Track(button)", "Track(other)"),
        script.replace("UMSW_Adopt3();", "/* UMSW_Adopt3(); */"),
        script.replace("UMSW_Adopt3();", "if (flag) UMSW_Adopt3();"),
        script.replace("UMSW_Adopt3();", "if (flag) { UMSW_Adopt3(); }"),
        script.replace("UMSW_Adopt3();", "UMSW_Adopt3(); UMSW_Adopt3();"),
        script.replace("InitLibs();UMSW_Adopt3();", "UMSW_Adopt3();InitLibs();"),
        format!("{code}\n{script}"),
    ] {
        assert!(verify(&data, &changed).is_err());
    }
}
