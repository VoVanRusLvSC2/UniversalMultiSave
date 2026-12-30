//! Validate marker publication, load and worker retention in the packed script.
//! Match complete token spans. Comments, split names and strings are not code.
use super::{key, Clock, Clocks};
use crate::{
    packed::{delimiters, positions, tokens, Words},
    transfer::{registry::layout::declaration, Names},
};
use std::collections::HashMap;
type Check<T> = Result<T, String>;

fn once(w: Words, code: &str, label: &str) -> Check<()> {
    if positions(w, &tokens(code)?).count() != 1 {
        return Err(format!("Missing or repeated {label}"));
    }
    Ok(())
}
pub fn preflight(w: Words, fields: Vec<String>, clocks: &Clocks) -> Check<()> {
    if fields.is_empty() {
        return Ok(());
    }
    once(w, &super::preflight(fields, clocks), "marker preflight")?;
    once(
        w,
        r#"UMSX_Bind(24,TriggerCreate("UMSR_CheckMarkers"));"#,
        "marker preflight registration",
    )
}
fn numeric(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}
fn decimal(t: &str) -> bool {
    t.split_once('.')
        .map_or_else(|| numeric(t), |(a, b)| numeric(a) && numeric(b))
}
fn model(t: &str) -> bool {
    t.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c == '_' || c.is_alphanumeric()))
}
#[derive(Default)]
struct Inventory {
    fields: Vec<String>,
    checked: Names,
    clocks: Clocks,
}
impl Inventory {
    fn parse(rows: &[String]) -> Check<Self> {
        let mut out = Self::default();
        let mut models = HashMap::new();
        let mut required = Names::new();
        let mut arrays = Names::new();
        let mut seen = Names::new();
        for row in rows {
            let mut parts = row.split('\t');
            let Some(tag @ ("PersistentMarker" | "MarkerClock50" | "MarkerSeries50" | "Supported")) =
                parts.next()
            else {
                continue;
            };
            if parts.next() != Some("Ping") {
                if matches!(tag, "MarkerClock50" | "MarkerSeries50") {
                    return Err("Bad marker kind".into());
                }
                continue;
            }
            let name = parts
                .next()
                .filter(|n| !n.is_empty())
                .ok_or("Missing marker field")?;
            match tag {
                "PersistentMarker" => {
                    if !seen.insert(name.into()) {
                        return Err(format!("Duplicate marker {name}"));
                    }
                    out.fields.push(name.into());
                }
                "MarkerClock50" => {
                    let id = out.clocks.len() + 1;
                    let number = parts.next().ok_or("Missing marker clock index")?;
                    let span = parts.next().ok_or("Missing marker clock span")?;
                    if number != id.to_string()
                        || !decimal(span)
                        || !span.parse::<f64>().is_ok_and(|v| v > 0.0 && v < 524288.0)
                        || parts.next().is_some()
                        || out.clocks.contains_key(name)
                    {
                        return Err(format!("Bad marker clock {name}"));
                    }
                    out.clocks.insert(
                        name.into(),
                        Clock {
                            id,
                            span: span.into(),
                            model: None,
                        },
                    );
                }
                "MarkerSeries50" => {
                    let value = parts.next().ok_or("Missing marker model")?;
                    if !model(value)
                        || parts.next().is_some()
                        || models.insert(name, value).is_some()
                    {
                        return Err(format!("Invalid marker history {name}"));
                    }
                }
                _ => {
                    let claim = parts.next().unwrap_or_default();
                    if claim.starts_with("Checked permanent marker ") {
                        out.checked.insert(declaration(name));
                    }
                    if claim.starts_with("Checked timed marker array.") {
                        arrays.insert(declaration(name));
                    }
                    if claim.starts_with("Checked marker generations.") {
                        required.insert(name.into());
                    }
                }
            }
        }
        for (field, m) in models {
            out.clocks
                .get_mut(field)
                .ok_or("Missing marker clock")?
                .model = Some(m.into());
            required.remove(field);
        }
        for family in arrays {
            let mut cells = seen.iter().filter(|s| declaration(s) == family).peekable();
            if cells.peek().is_none()
                || cells.any(|s| !out.clocks.get(s).is_some_and(|c| c.model.is_some()))
            {
                return Err("Missing array marker history".into());
            }
        }
        if !required.is_empty()
            || out.clocks.keys().any(|k| !seen.contains(k))
            || !out
                .checked
                .is_subset(&seen.iter().map(|k| declaration(k)).collect())
        {
            return Err("Missing marker family, clock or worker history".into());
        }
        Ok(out)
    }
}

fn history(w: Words, ends: &[usize], field: &str, c: &Clock) -> Check<()> {
    let id = key(field);
    let resolve = format!("UMSM50_Resolve{id}(uwMarkerSerial,{field})");
    let needle = tokens(&resolve)?;
    let mut workers = vec![];
    for (i, pair) in w.windows(2).enumerate() {
        if pair[1] != "(" || !pair[0].strip_prefix("UMSW_Run").is_some_and(numeric) {
            continue;
        }
        let start = ends[i + 1] + 1;
        if w.get(start) != Some(&"{") {
            continue;
        }
        let body = &w[start..ends[start]];
        if positions(body, &needle).next().is_some() {
            workers.push(body);
        }
    }
    let [mut body] = workers.as_slice() else {
        return Err(format!("Missing marker worker {field}"));
    };
    let cells: Vec<_> = body
        .windows(7)
        .filter_map(|s| match s {
            ["uwMarkerSerial", "=", cell, "[", "uwSlot", "]", ";"]
                if cell.strip_prefix("uwDataint").is_some_and(numeric) =>
            {
                Some(*cell)
            }
            _ => None,
        })
        .collect();
    let [cell] = cells.as_slice() else {
        return Err(format!("Missing marker frame {field}"));
    };
    for step in [
        format!(
            "{field}=UMSM50_Publish{id}({field},PingLastCreated(),{});",
            c.span
        ),
        format!("uwMarkerSerial=umsm50Serial{id};"),
        format!("{cell}[uwSlot]=uwMarkerSerial;"),
        format!("uwMarkerRef={resolve};"),
        "uwMarkerRef>0".into(),
        "PingSetPosition(uwMarkerRef,".into(),
    ] {
        let pat = tokens(&step)?;
        let offset = positions(body, &pat)
            .next()
            .ok_or_else(|| format!("Broken marker continuation {field}"))?;
        body = &body[offset + pat.len()..];
    }
    for template in ["MarkerSeries50", "MarkerSeriesIO50", "MarkerSeriesCheck50"] {
        once(w, &c.template(template, field)?, field)?;
    }
    once(w, &format!("if(!UMSM50_Valid{id}())"), field)
}

pub fn verify(w: Words, rows: &[String], packed: bool) -> Check<()> {
    let inventory = Inventory::parse(rows)?;
    let Inventory {
        fields,
        checked,
        clocks,
    } = inventory;
    let count = |prefix: &str| w.iter().filter(|s| s.starts_with(prefix)).count();
    if count("UMSP50_Arm") != 3 * clocks.len()
        || count("UMSM50_Resolve")
            != clocks
                .iter()
                .filter(|(_, c)| c.model.is_some())
                .map(|(field, _)| {
                    if super::arrays::cell(field).is_some() {
                        1
                    } else {
                        2
                    }
                })
                .sum::<usize>()
    {
        return Err("Unreported marker history or clock".into());
    }
    if fields.is_empty() {
        return Ok(());
    }
    let ends = delimiters(w)?;
    if packed {
        preflight(w, fields.clone(), &clocks)?;
    }
    super::arrays::verify(w, &clocks, rows)?;
    for (field, c) in &clocks {
        let n = c.id;
        let publication = if c.model.is_some() {
            if super::arrays::cell(field).is_some() {
                for template in ["MarkerSeries50", "MarkerSeriesIO50", "MarkerSeriesCheck50"] {
                    once(w, &c.template(template, field)?, field)?;
                }
                once(w, &format!("if(!UMSM50_Valid{}())", key(field)), field)?;
            } else {
                history(w, &ends, field, c)?;
            }
            format!("return UMSP50_Arm{n}(id,span);")
        } else {
            format!("{field}=UMSP50_Arm{n}(PingLastCreated(),{});", c.span)
        };
        once(w, &c.template("MarkerClock50", field)?, field)?;
        once(w, &publication, field)?;
        once(w, &format!("if(!UMSP50_Record{n}())"), field)?;
    }
    // Only the literal model and duration vary in a direct constructor.
    // Rebuild both functions to catch out-of-order branches and omitted slots.
    let mut functions = Vec::new();
    for name in ["UMSR_SavePings", "UMSR_LoadPings"] {
        let starts: Vec<_> = positions(w, &["void", name, "(", ")", "{"]).collect();
        let [start] = starts.as_slice() else {
            return Err(format!("Missing or repeated {name}"));
        };
        functions.push(&w[*start..=ends[start + 4]]);
    }
    let load = functions[1];
    let mut guarded = Names::new();
    let mut factories = Vec::new();
    for field in &fields {
        let prefix = format!("{field}=PingCreate(PlayerGroupAll(),");
        let p = tokens(&prefix)?;
        let starts: Vec<_> = positions(load, &p).collect();
        let [start] = starts.as_slice() else {
            return Err(format!("Missing marker factory {field}"));
        };
        let m = load.get(start + p.len()).ok_or("Missing marker model")?;
        let id = key(field);
        let duration_prefix =
            format!(r#"{prefix}{m},UMS_LoadPoint("{id}"),UMS_LoadColor("{id}"),"#);
        let span = load
            .get(start + tokens(&duration_prefix)?.len())
            .ok_or("Missing marker duration")?;
        if !model(m)
            || !decimal(span)
            || !span.parse::<f64>().is_ok_and(|d| d == 0.0 || d == 524287.0)
            || clocks
                .get(field)
                .is_some_and(|c| c.span != *span || c.model.as_deref().is_some_and(|s| s != *m))
        {
            return Err(format!("Invalid marker factory {field}"));
        }
        factories.push((field.clone(), super::factory(field, m, span)));
        if clocks.contains_key(field)
            || checked.contains(&declaration(field))
            || load.contains(&format!("\"Persistent marker mismatch {id}\"").as_str())
            || load.contains(&format!("\"Timed marker mismatch {id}\"").as_str())
        {
            guarded.insert(field.clone());
        }
    }
    let finite = fields
        .iter()
        .filter(|s| {
            clocks.contains_key(*s)
                || load.contains(&format!("\"Timed marker mismatch {}\"", key(s)).as_str())
        })
        .cloned()
        .collect();
    let (src, _) = super::emit(factories, &clocks, &guarded, &finite)?;
    let expected = tokens(&src)?;
    let pairs = delimiters(&expected)?;
    for body in functions {
        let i = positions(&expected, &body[..5])
            .next()
            .ok_or("Missing marker transfer")?;
        if body != &expected[i..=pairs[i + 4]] {
            return Err(format!("Incomplete marker transfer {}", body[1]));
        }
    }
    Ok(())
}
