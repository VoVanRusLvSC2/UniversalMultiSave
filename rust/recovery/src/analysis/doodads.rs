//! One AST covers the map body and generated wait workers. The two sides
//! retain separate offsets, so an invalid span cannot overwrite a boundary.
use super::{input, Analysis, Failure, Scalar};
use std::collections::{BTreeSet, HashMap};
use ums_galaxy::{
    frames::registrations::patch,
    positions::Positions,
    presentation::doodads::{Defaults, Journal},
};

type Output = (String, String, String);
struct Site {
    begin: usize,
    end: usize,
    target: String,
    kind: String,
    values: Vec<String>,
    literal: Option<i64>,
}
fn invalid() -> Failure {
    Failure::InvalidPlan("Malformed Recovery doodad site".into())
}
impl Site {
    fn parse(row: serde_json::Value) -> Result<Self, Failure> {
        let mut row = match row {
            serde_json::Value::Array(items) if matches!(items.len(), 5 | 6) => items,
            _ => return Err(invalid()),
        };
        let literal = if row.len() == 6 {
            Some(row.pop().unwrap().as_i64().ok_or_else(invalid)?)
        } else {
            None
        };
        let (begin, end, target, kind, values) =
            serde_json::from_value(serde_json::Value::Array(row)).map_err(|_| invalid())?;
        Ok(Self {
            begin,
            end,
            target,
            kind,
            values,
            literal,
        })
    }
}
impl Analysis<'_> {
    pub fn doodads(
        &mut self,
        code: String,
        runtime: String,
        ids: BTreeSet<i32>,
        read: impl FnOnce(&BTreeSet<i32>) -> Defaults,
    ) -> Result<Output, Failure> {
        if ids.is_empty()
            || [code.as_str(), &runtime]
                .iter()
                .any(|s| s.contains("UMSD47_"))
            || !(code.contains("ActorFromDoodad") || runtime.contains("ActorFromDoodad"))
        {
            return Ok((code, runtime, String::new()));
        }
        let base = code.find("void libA55E0401_InitLib (").unwrap_or(0);
        let Some(offset) = code[base..].find("// Global Structures") else {
            return Ok((code, runtime, String::new()));
        };
        let (header, tail) = code.split_at(base + offset);
        let boundary = tail.chars().count() + 1;
        let parsed = input(format!("{tail}\n{runtime}"));
        let positions = Positions::new(&parsed);
        let raw = self
            .request("umsDoodadActions", &[Scalar::Text(parsed)])?
            .ok_or_else(invalid)?;
        let rows: Vec<serde_json::Value> = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let sites = rows
            .into_iter()
            .map(Site::parse)
            .collect::<Result<Vec<_>, _>>()?;
        if sites.is_empty() {
            return Ok((code, runtime, String::new()));
        }
        let any = |kind: &str| sites.iter().any(|s| s.kind == kind);
        let mut journal = Journal {
            ids,
            ..Journal::default()
        };
        let Defaults { coordinates, tints } = if any("T") || any("Z") || any("XY") {
            read(&journal.ids)
        } else {
            Defaults::default()
        };
        if any("T") {
            journal.tints = Some(tints);
        }
        if any("Z") {
            journal.heights = coordinates
                .iter()
                .map(|(id, xyz)| (*id, xyz[2].clone()))
                .collect();
        }
        let mut commands = HashMap::new();
        let mut map = vec![];
        let mut workers = vec![];
        for Site {
            begin,
            end,
            target,
            kind,
            values,
            literal,
        } in sites
        {
            let id = match literal {
                Some(n) => match i32::try_from(n) {
                    Ok(i) if journal.ids.contains(&i) => Some(i),
                    _ => continue,
                },
                None => None,
            };
            let call = match (kind.as_str(), values.as_slice(), id) {
                ("A", [_, _, _, _], None) => {
                    let mut sample = vec!["ActorFromDoodad(DoodadFromId(1))".into()];
                    sample.extend_from_slice(&values);
                    if self
                        .presentation_token("libNtve_gf_PlayAnimation", &sample)?
                        .is_none()
                    {
                        continue;
                    }
                    let command = values.join(", ");
                    let n = commands.entry(command.clone()).or_insert_with(|| {
                        journal.commands.push(command);
                        journal.commands.len()
                    });
                    format!("UMSD47_Animation({target},{n})")
                }
                ("XY", [x, y], Some(i)) => {
                    let Some([a, b, _]) = coordinates.get(&i) else {
                        continue;
                    };
                    journal.origins.insert(i, [a.clone(), b.clone()]);
                    journal.moves.push(i);
                    format!("UMSD47_Move({target},{x},{y})")
                }
                ("T", [color, hdr], None) => format!("UMSD47_Tint({target},{color},{hdr})"),
                ("Z", [z], key) => {
                    if let Some(i) = key {
                        journal.direct.push(i);
                    }
                    format!("UMSD47_Height({target},{z})")
                }
                _ => return Err(invalid()),
            };
            let (lo, hi) = (positions.scalar(begin), positions.scalar(end));
            if lo >= hi {
                return Err(invalid());
            }
            if lo >= boundary {
                workers.push((lo - boundary, hi - boundary, call));
            } else if hi < boundary {
                map.push((lo, hi, call));
            } else {
                return Err(Failure::InvalidPlan(
                    "Doodad action crosses generated source boundary".into(),
                ));
            }
        }
        let count = map.len() + workers.len();
        if count == 0 {
            return Ok((code, runtime, String::new()));
        }
        journal.moves.sort_unstable();
        journal.direct.sort_unstable();
        let (hooks, replay) = journal.emit();
        let map = patch(tail, map).map_err(Failure::InvalidPlan)?;
        let workers = patch(&runtime, workers).map_err(Failure::InvalidPlan)?;
        Ok((
            format!("{header}{hooks}\n{map}"),
            format!("{workers}\n{replay}"),
            journal.report(count),
        ))
    }
}
