//! Source-preserving edits for marker releases, delayed updates and expiries.
use super::{key, Clock};
use crate::{
    calls::Syntax, positions::Positions, source::ScalarText, templates::render, transfer::Names,
    vision::hooks::Site,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

struct Coordinates<'a> {
    scalars: ScalarText<'a>,
    offsets: Positions,
    length: usize,
}

impl<'a> Coordinates<'a> {
    fn new(source: &'a str, parsed: &str) -> Self {
        Self {
            scalars: ScalarText::new(source),
            offsets: Positions::new(parsed),
            length: source.chars().count(),
        }
    }
    fn byte(&self, utf16: usize, prefix: usize) -> Option<usize> {
        let pos = self.offsets.scalar(utf16);
        if self.offsets.scalar(utf16.saturating_add(1)) == pos {
            return None;
        }
        let local = pos.checked_sub(prefix)?;
        (local <= self.length).then(|| self.scalars.byte(local))
    }
}

pub type DropSite = (usize, usize, String, usize, usize);

pub fn release(
    source: &str,
    parsed: &str,
    arrays: &Names,
    mut calls: Vec<DropSite>,
) -> Result<String, String> {
    let offsets = Coordinates::new(source, parsed);
    calls.sort();
    let mut used = BTreeSet::new();
    let mut result = String::new();
    let mut cursor = 0;
    for (a, b, base, l, r) in calls {
        if !arrays.contains(&base) {
            continue;
        }
        let [Some(a), Some(b), Some(l), Some(r)] = [a, b, l, r].map(|unit| offsets.byte(unit, 0))
        else {
            return Err("Invalid marker release range".into());
        };
        if !(cursor <= a
            && a < l
            && l < r
            && r < b
            && source[a..b].starts_with("PingDestroy")
            && source[a..b].ends_with(')'))
        {
            return Err("Invalid marker release range".into());
        }
        result.push_str(&source[cursor..a]);
        result.push_str(&format!("UMSR47_Drop_{base}({})", &source[l..r]));
        used.insert(base);
        cursor = b;
    }
    result.push_str(&source[cursor..]);
    let head = used
        .iter()
        .map(|base| render(galaxy!("PingDrop"), &[("array", base)]))
        .collect::<String>();
    Ok(head + &result)
}

pub fn resume(
    source: &str,
    parsed: &str,
    prefix: usize,
    name: &str,
    raw: [usize; 5],
    timed: bool,
) -> Option<String> {
    let offsets = Coordinates::new(source, parsed);
    let [Some(capture), Some(start), Some(end), Some(left), Some(right)] =
        raw.map(|unit| offsets.byte(unit, prefix))
    else {
        return None;
    };
    if !(capture <= start
        && start < left
        && left < right
        && right < end
        && source[..capture].ends_with(';')
        && source[start..end].starts_with("PingSetPosition")
        && source[left..right].starts_with("PingLastCreated"))
    {
        return None;
    }
    let rest = source[end..].trim_start().strip_prefix(';')?;
    let replace = |value: &str| format!("{}{value}{}", &source[start..left], &source[right..end]);
    let (reset, step) = if timed {
        let (head, body) = galaxy!("MarkerSeriesResume50").split_once("// @position")?;
        let update = replace("uwMarkerRef");
        let stamp = key(name);
        let args = [
            ("key", stamp.as_str()),
            ("field", name),
            ("update", update.as_str()),
        ];
        (render(head, &args), render(body, &args))
    } else {
        (
            galaxy!("MarkerCapture").into(),
            render(
                galaxy!("MarkerResume"),
                &[
                    ("field", name),
                    ("restored", &replace(name)),
                    ("original", &source[start..end]),
                ],
            ),
        )
    };
    Some(format!(
        "{}{reset}{}{step}{rest}",
        &source[..capture],
        &source[capture..start]
    ))
}

pub type Timings = HashMap<String, (String, String)>;
pub struct Publication {
    pub units: [String; 2],
    pub clocks: Vec<(String, Clock)>,
}

pub fn publications(
    mut units: [String; 2],
    libraries: &[String],
    sites: [Vec<Site>; 2],
    fields: Timings,
    existing: usize,
) -> Result<Publication, String> {
    let mut found = BTreeMap::<String, Vec<(usize, usize, usize)>>::new();
    for (component, calls) in sites.into_iter().enumerate() {
        if calls.is_empty() {
            continue;
        }
        let syntax = Syntax::parse(&units[component])?;
        let ts = &syntax.items;
        let offsets = ScalarText::new(&units[component]);
        for (start, _, name) in calls {
            if name != "PingLastCreated" {
                continue;
            }
            let Ok(i) = ts.binary_search_by_key(&start, |tok| tok.start) else {
                continue;
            };
            if i < 2
                || i + 2 >= ts.len()
                || ts[i].text != name
                || ts[i - 1].text != "="
                || ts[i + 1].text != "("
                || ts[i + 2].text != ")"
            {
                continue;
            }
            let field = ts[i - 2].text;
            if !fields.contains_key(field) {
                continue;
            }
            found.entry(field.into()).or_default().push((
                component,
                offsets.byte(start),
                offsets.byte(ts[i + 2].end),
            ));
        }
    }
    let mut edits = vec![];
    let mut helpers = String::new();
    let mut clocks = vec![];
    for (field, positions) in found {
        let [(part, start, end)] = positions.as_slice() else {
            continue;
        };
        if libraries.iter().any(|lib| lib.contains(&field)) {
            continue;
        }
        let id = existing + clocks.len() + 1;
        let (span, model) = &fields[&field];
        let stamp = key(&field);
        let series = units[1].contains(&format!("UMSM50_Resolve{stamp}("));
        let clock = Clock {
            id,
            span: span.clone(),
            model: series.then(|| model.clone()),
        };
        helpers += &clock.format(galaxy!("MarkerClock50"), &field);
        let replacement = if series {
            helpers += &clock.format(galaxy!("MarkerSeries50"), &field);
            format!("UMSM50_Publish{stamp}({field},PingLastCreated(),{span})")
        } else {
            format!("UMSP50_Arm{id}(PingLastCreated(),{span})")
        };
        edits.push((*part, *start, *end, replacement));
        clocks.push((field, clock));
    }
    for field in fields.keys() {
        if units[1].contains(&format!("UMSM50_Resolve{}(", key(field)))
            && !clocks
                .iter()
                .any(|(path, c)| path == field && c.model.is_some())
        {
            return Err(format!("Unmatched marker frame for {field}"));
        }
    }
    edits.sort();
    for (part, start, end, value) in edits.into_iter().rev() {
        units[part].replace_range(start..end, &value);
    }
    units[1].insert_str(0, &helpers);
    Ok(Publication { units, clocks })
}
