//! Integer loop bounds are evaluated once, at the original call site.
use super::{any_of, Worker};

pub type Bounds = Vec<(usize, String, String)>;
pub type Pinned = (String, Vec<(String, String)>);
pub fn pin(actions: &str, body: &str, bounds: Bounds) -> Result<Pinned, String> {
    let mut lines: Vec<String> = actions.lines().map(String::from).collect();
    let mut slots = vec![];
    for (line, start, end) in bounds {
        let error = "ambiguous loop bound";
        let target = lines
            .get_mut(line.checked_sub(1).ok_or(error)?)
            .ok_or(error)?;
        if !target.trim().starts_with("IntLoopBegin(") || body.contains("uwBound47") {
            return Err(error.into());
        }
        let lo = format!("uwBound47Start{line}");
        let hi = format!("uwBound47End{line}");
        *target = format!("{lo}={start};\n{hi}={end};\nIntLoopBegin({lo},{hi});");
        slots.push(("int".into(), lo));
        slots.push(("int".into(), hi));
    }
    Ok((lines.join("\n"), slots))
}

pub fn loop_end(previous: &str) -> Option<&str> {
    let (a, b) = previous
        .strip_prefix("IntLoopBegin(")?
        .strip_suffix(");")?
        .split_once(',')?;
    if let Some(key) = a.strip_prefix("uwBound47Start") {
        return (!key.is_empty()
            && key.bytes().all(|c| c.is_ascii_digit())
            && b.strip_prefix("uwBound47End") == Some(key))
        .then_some(b);
    }
    let (lo, hi) = (a.trim(), b.trim());
    if lo.starts_with('+') || hi.starts_with('+') {
        return None;
    }
    (lo.parse::<i32>().ok()? <= hi.parse::<i32>().ok()?).then_some(hi)
}

pub(super) fn condition(workers: &[Worker]) -> String {
    let mut tests = Vec::new();
    for (owner, _, body, _, _) in workers {
        let steps = body.lines().filter_map(|line| {
            let value = line
                .trim_start()
                .strip_prefix("uwLoop[uwSlot]=IntLoopCurrent(); // cursor ")?;
            let id = value.trim_end();
            (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
                .then(|| format!("uwStep[i]=={id}"))
        });
        let pcs = any_of(steps);
        if !pcs.is_empty() {
            tests.push(format!("(uwOwner[i]=={owner} && ({pcs}))"));
        }
    }
    any_of(tests)
}
