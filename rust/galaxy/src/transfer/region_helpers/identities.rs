//! Audit both identity tables and the sparse movement projection. A placed
//! region occupies id + 2. A startup object must never claim that key, even
//! when the colliding placed region is only used by another execution.
use crate::{
    inventory::region_keys::Keys,
    packed::{delimiters, positions, tokens, Words},
    transfer::{listeners::packed::expand, modules::motion_codec},
};
use std::collections::{BTreeSet, HashMap, HashSet};

type Manifest<'a> = Option<&'a BTreeSet<i64>>;
type Bodies<'a> = HashMap<&'a str, Words<'a>>;

fn definitions<'a>(words: Words<'a>, names: &[&str]) -> Result<Bodies<'a>, String> {
    let links = delimiters(words)?;
    let mut out = Bodies::new();
    for (i, pair) in words.windows(2).enumerate() {
        if pair[1] != "(" || !names.contains(&pair[0]) {
            continue;
        }
        let open = links[i + 1] + 1;
        if words.get(open) == Some(&"{")
            && out.insert(pair[0], &words[open + 1..links[open]]).is_some()
        {
            return Err(format!("Duplicate region function {}", pair[0]));
        }
    }
    Ok(out)
}

const TABLES: [&str; 4] = [
    "UMSF47_FindPlaced",
    "UMSF47_RegionValue",
    "UMSW_FindPlaced",
    "UMSW_RegionValue",
];

// Recover the full ordered namespace, including delegated cells not listed
// as standalone fields. Re-emission checks every branch of the balanced tree.
fn namespace(encoder: Words, manifest: Manifest) -> Result<Keys, String> {
    let links = delimiters(encoder)?;
    let mut placed = vec![];
    let mut anchors = vec![];
    for i in positions(encoder, &["if", "(", "area", "=="]) {
        let end = links[i + 1];
        let value = encoder
            .get(i + 4..end)
            .filter(|v| !v.is_empty())
            .ok_or("Malformed startup region")?;
        if let ["RegionFromId", "(", number, ")"] = value {
            let id = number
                .parse::<i32>()
                .map_err(|_| "Invalid placed region ID")?;
            if manifest.is_some_and(|ids| !ids.contains(&i64::from(id))) {
                return Err(format!("Missing placed region {id}"));
            }
            placed.push(id);
        } else {
            let name = value.concat();
            if tokens(&name)? != value || value.contains(&"(") {
                return Err(format!("Malformed region expression {name}"));
            }
            anchors.push((name, String::new()));
        }
    }
    Keys::new(placed, anchors)
}

pub fn startup(words: Words, rows: &[String], manifest: Manifest) -> Result<usize, String> {
    let mut claims = vec![];
    for row in rows {
        if (row.starts_with("Supported\tregion\t") || row.starts_with("Partial\tregion\t"))
            && [
                "\tStartup identity,",
                "\tOrdered shared registration",
                "\tOwned union.",
            ]
            .iter()
            .any(|marker| row.contains(marker))
        {
            claims.push(
                row.split('\t')
                    .nth(2)
                    .ok_or("Missing region name")?
                    .to_owned(),
            );
        }
    }
    if claims.is_empty() {
        return Ok(0);
    }
    let claims = expand(rows, &claims)?;
    let bodies = definitions(words, &TABLES)?;
    let encoder = bodies
        .get(TABLES[0])
        .ok_or("Missing field region encoder")?;
    let keys = namespace(encoder, manifest)?;
    let mut paths: HashSet<_> = keys
        .startup
        .iter()
        .map(|(name, _, _)| name.as_str())
        .collect();
    for (path, _, key) in &keys.startup {
        if manifest.is_some_and(|ids| ids.contains(&i64::from(key - 2))) {
            return Err(format!("Startup region collides with placed region {path}"));
        }
    }
    for path in &claims {
        if !paths.remove(path.as_str()) {
            return Err(format!("Missing or duplicate region {path}"));
        }
    }
    let generated = keys.keys();
    let expected = tokens(&generated)?;
    let reference = definitions(&expected, &TABLES[2..])?;
    for (i, name) in TABLES.iter().enumerate() {
        if i >= 2 && bodies.len() == 2 {
            break;
        }
        if bodies.get(name)
            != Some(
                reference
                    .get(TABLES[2 + i % 2])
                    .ok_or("Missing region template")?,
            )
        {
            return Err(format!("Changed region identity table {name}"));
        }
    }
    Ok(claims.len())
}

const SLOT: &str = "UMSF47_MotionId";
const MOVE: &str = "UMSF47_RegionMotion";
const STAGES: [&str; 3] = ["UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoRestore"];

/// Check intervals without expanding an untrusted count into a vector.
fn projection(
    mut body: Words,
    count: usize,
    manifest: Manifest,
) -> Result<Vec<(usize, i64)>, String> {
    let mut next = 0;
    let mut previous = None;
    let mut intervals = vec![];
    while let ["if", "(", "slot", "<=", end, ")", "{", "return", "slot", "+", offset, ";", "}", rest @ ..] =
        body
    {
        let last = end
            .parse::<usize>()
            .map_err(|_| "Invalid placed region interval")?;
        let delta = offset
            .parse::<i32>()
            .map_err(|_| "Invalid placed region offset")?;
        if last < next || last >= count || delta < 0 || previous.is_some_and(|p| p >= delta) {
            return Err("Invalid or overlapping placed region interval".into());
        }
        let delta64 = i64::from(delta);
        let lo = next as i64 + delta64;
        let hi = last as i64 + delta64;
        if hi > i64::from(i32::MAX)
            || manifest.is_some_and(|ids| ids.range(lo..=hi).count() != last - next + 1)
        {
            return Err("Placed region missing from packaged Regions".into());
        }
        intervals.push((last, delta64));
        next = last + 1;
        previous = Some(delta);
        body = rest;
    }
    if next != count || body != ["return", "-", "1", ";"] {
        return Err("Incomplete placed region projection".into());
    }
    Ok(intervals)
}

pub fn motion(words: Words, rows: &[String], manifest: Manifest) -> Result<usize, String> {
    let mut claims = rows.iter().filter(|row| row.starts_with("PlacedMotion\t"));
    let Some(row) = claims.next() else {
        return Ok(0);
    };
    let count = row
        .strip_prefix("PlacedMotion\tregion\t")
        .and_then(|r| r.split('\t').next()?.parse::<usize>().ok())
        .filter(|&n| n > 0 && n <= i32::MAX as usize && manifest.is_none_or(|ids| n <= ids.len()))
        .ok_or("Malformed placed region inventory")?;
    if claims.next().is_some() {
        return Err("Duplicate placed region inventory".into());
    }
    let code = definitions(words, &[SLOT, MOVE, STAGES[0], STAGES[1], STAGES[2]])?;
    let intervals = projection(
        code.get(SLOT).ok_or("Missing placed region projection")?,
        count,
        manifest,
    )?;
    let generated = motion_codec(count, &intervals);
    let canonical = tokens(&generated)?;
    let template = definitions(&canonical, &[SLOT, MOVE])?;
    for name in [SLOT, MOVE] {
        if code.get(name) != Some(template.get(name).ok_or("Missing motion template")?) {
            return Err(format!("Changed motion codec {name}"));
        }
    }
    for (phase, arg) in STAGES.into_iter().zip(["0", "1", "2"]) {
        let body = code
            .get(phase)
            .ok_or_else(|| format!("Missing motion phase {phase}"))?;
        if positions(body, &["!", MOVE, "(", arg, ")", ")", "{"]).count() != 1 {
            return Err(format!("Invalid placed region hook in {phase}"));
        }
    }
    if positions(words, &[MOVE, "("]).count() != 4 {
        return Err("Unexpected motion hook".into());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::modules::motion_runtime;

    #[test]
    fn detect_masked_key_collisions_and_shadowed_paths() {
        let ids = vec![0, 1, 3, 7, 9, 10, 12, 17, i32::MAX - 2];
        let k = Keys::new(ids.clone(), vec![("a[2].zone".into(), String::new())]).unwrap();
        let code = (k.fields() + &k.waits()).replace("\r\n", "\n");
        let mut physical: BTreeSet<_> = ids.into_iter().map(i64::from).collect();
        let rows = ["Supported\tregion\ta[2].zone\tStartup identity, shared".to_string()];
        let verify = |s: &str, m: &BTreeSet<i64>| startup(&tokens(s).unwrap(), &rows, Some(m));
        assert_eq!(verify(&code, &physical), Ok(1));
        for change in [
            code.replacen("area==a[2].zone", "area==a[2].zo ne", 1),
            code.replacen("if (key<", "if (key>", 1),
            code.replacen(
                "return null;\n}\nint[16]",
                "return a[2].zone;\n}\nint[16]",
                1,
            ),
            code.replacen("UMSW_RegionValue", "Other", 1),
            code.replace("2147483646", "7"),
        ] {
            assert!(verify(&change, &physical).is_err())
        }
        physical.insert(i64::from(i32::MAX - 3));
        assert!(verify(&code, &physical).is_err());
    }
    #[test]
    fn motion_checks_gaps_and_transfer_body() {
        let ids = [1, 2, 4, 10, 11];
        let source = motion_runtime(&ids);
        let mut script = source;
        for (i, name) in STAGES.iter().enumerate() {
            script += &format!("void {name}(){{if(!{MOVE}({i})){{return;}}}}");
        }
        let m = BTreeSet::from([1, 2, 4, 10, 11]);
        let rows = ["PlacedMotion\tregion\t5".to_string()];
        let check = |s: &str| motion(&tokens(s).unwrap(), &rows, Some(&m));
        assert_eq!(check(&script), Ok(5));
        for bad in [
            script.replace("slot+2", "slot+3"),
            script.replace("RegionGetOffset", "Other"),
            script.replace("if(!", "if("),
            script.replace("slot<=1", "slot<=1999999999"),
        ] {
            assert!(check(&bad).is_err())
        }
    }
}
