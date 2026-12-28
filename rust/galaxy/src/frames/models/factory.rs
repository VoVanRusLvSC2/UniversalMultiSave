//! Validate each Recovery-proven factory against the exact normalized worker
//! line. A second pass may have rewritten a constructor or its assignment.
use super::*;

type Shapes = HashMap<String, String>;
type Messages = Vec<(usize, Value, String)>;
type Constructor = (
    String,
    usize,
    String,
    Vec<String>,
    Messages,
    String,
    usize,
    Messages,
);
type Choice = (usize, Vec<String>, usize);
type Binding = (usize, String, String, String, String, String);

pub(super) fn declarations(source: &str) -> Result<Shapes, String> {
    let syntax = Syntax::parse(source)?;
    let mut shapes = Shapes::new();
    for row in syntax.items.chunk_by(|a, b| a.line == b.line) {
        let [kind, dims @ .., name, end] = row else {
            continue;
        };
        if kind.text == "actor"
            && name.kind == Kind::Name
            && end.text == ";"
            && dims.len().is_multiple_of(3)
            && dims.as_chunks::<3>().0.iter().all(|[l, n, r]| {
                l.text == "[" && n.text.bytes().all(|b| b.is_ascii_digit()) && r.text == "]"
            })
        {
            shapes.insert(name.text.into(), dims.iter().map(|t| t.text).collect());
        }
    }
    Ok(shapes)
}

fn extent(shape: &str) -> Option<usize> {
    shape.strip_prefix('[')?.strip_suffix(']')?.parse().ok()
}

fn setup(
    target: &str,
    ctor: &str,
    inputs: &[Pair],
    values: &[String],
    call: &str,
) -> Result<String, String> {
    if inputs.len() != values.len() || !target.trim().starts_with(&format!("{ctor}(")) {
        return Err("unexpected visual factory".into());
    }
    let mut lines = inputs
        .iter()
        .zip(values)
        .map(|((_, v), e)| format!("{v}={e};"))
        .collect::<Vec<_>>();
    lines.push(call.into());
    Ok(lines.join("\n"))
}

fn annotate(
    lines: &mut [String],
    var: &str,
    variant: &mut Variant,
    messages: Messages,
    post: bool,
) -> Result<(), String> {
    for (number, expression, op) in messages {
        let value = if post && op == "team" {
            let key = format!("uwModel47_team{}", variant.line);
            variant.inputs.push(("string".into(), key.clone()));
            let colors: Vec<(usize, String)> =
                serde_json::from_value(expression).map_err(|e| e.to_string())?;
            for (site, tint) in colors {
                let target = row(lines, site)?;
                if !target.trim().starts_with("ActorSend(") {
                    return Err("unexpected visual branch span".into());
                }
                *target = format!("{key}={tint};\nActorSend({var},{key});");
            }
            key
        } else {
            let target = row(lines, number)?;
            if !target.trim().starts_with(&format!("{op}(")) {
                return Err("unexpected actor message span".into());
            }
            let expression = expression.as_str().ok_or("invalid actor expression")?;
            if !post || op == "ActorSend" {
                let key = format!("uwModel47_msg{number}");
                let ty = if op == "ActorSend" { "string" } else { "fixed" };
                variant.inputs.push((ty.into(), key.clone()));
                let host = if post {
                    var
                } else {
                    "libNtve_gf_ActorLastCreated()"
                };
                *target = format!("{key}={expression};\n{op}({host},{key});");
                key
            } else {
                expression.to_owned()
            }
        };
        let op = if op == "team" { "ActorSend" } else { &op };
        variant.call.push(' ');
        variant.call.push_str(
            &PARTS["message"]
                .replace("$op", op)
                .replace("$value", &value),
        );
    }
    Ok(())
}

// Replace only identifier tokens, never user-provided strings or comments.
fn substitute(source: &str, names: &HashMap<&str, String>) -> Result<String, String> {
    let mut result = String::new();
    let mut rest = source.chars();
    let mut prev = 0;
    for t in tokens(source) {
        let t = t.map_err(|e| e.to_string())?;
        if let Some(name) = names.get(t.text) {
            result.extend(rest.by_ref().take(t.start - prev));
            rest.by_ref().take(t.end - t.start).for_each(drop);
            result.push_str(name);
            prev = t.end;
        }
    }
    result.push_str(rest.as_str());
    Ok(result)
}

impl Plan {
    /// Evaluate the destination index once, after the constructor arguments.
    fn indexed(
        &mut self,
        statement: &mut String,
        base: &str,
        shape: &str,
        var: &str,
        v: &Variant,
    ) -> Result<(), String> {
        let sub = var
            .strip_prefix(base)
            .and_then(|s| s.strip_prefix('['))
            .and_then(|s| s.strip_suffix(']'))
            .filter(|s| !s.is_empty() && !s.contains([';', '[', ']']) && extent(shape).is_some())
            .ok_or("unresolved actor subscript")?;
        if statement
            .trim()
            .strip_prefix(var)
            .and_then(|s| s.trim_start().strip_prefix('='))
            .map(str::trim_start)
            != Some("libNtve_gf_ActorLastCreated();")
        {
            return Err("noncanonical actor assignment".into());
        }
        let cursor = format!("uwModel47_index{}", v.line);
        self.locals.push(format!("int {cursor};"));
        let mut lines = vec![
            format!("{cursor}={sub};"),
            PARTS["bind"].replace("$target", &format!("{base}[{cursor}]")),
        ];
        for (kind, name) in &v.inputs {
            let ty = storage_type(kind);
            self.locals
                .extend([format!("{ty} {name};"), format!("{ty}{shape} {name}Cells;")]);
            lines.push(format!("{name}Cells[{cursor}]={name};"));
        }
        *statement = lines.join("\n");
        for index in indices(shape)? {
            let mut slots = vec![];
            let mut names = HashMap::new();
            for (kind, name) in &v.inputs {
                let key = format!("{name}Cells{index}");
                names.insert(name.as_str(), key.clone());
                slots.push((kind.clone(), key));
            }
            self.add(
                &format!("{base}{index}"),
                v.line,
                slots,
                substitute(&v.call, &names)?,
            );
        }
        Ok(())
    }

    pub(super) fn factories(
        &mut self,
        lines: &mut [String],
        live: &HashSet<String>,
        shapes: &Shapes,
        json: &str,
    ) -> Result<(), String> {
        let raw: Vec<Vec<Value>> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut counts = HashMap::new();
        let mut candidates = vec![];
        for mut fields in raw {
            let choices: Vec<Choice> = if fields.len() == 9 {
                serde_json::from_value(fields.pop().unwrap()).map_err(|e| e.to_string())?
            } else {
                vec![]
            };
            let entry: Constructor =
                serde_json::from_value(Value::Array(fields)).map_err(|e| e.to_string())?;
            *counts.entry(entry.5.clone()).or_insert(0usize) += 1;
            candidates.push((entry, choices));
        }
        for ((var, line, ctor, mut params, before, base, assignment, post), choices) in candidates {
            let Some(shape) = shapes.get(&base).filter(|_| live.contains(&base)) else {
                continue;
            };
            if assignment != 0 && counts[&base] != 1 {
                return Err("mixed dynamic visual factories".into());
            }
            if assignment == 0
                && (if shape.is_empty() {
                    var != base
                } else {
                    !indices(shape)?
                        .iter()
                        .any(|idx| var.strip_prefix(&base) == Some(idx))
                })
            {
                return Err("invalid actor index".into());
            }
            let mut host = String::new();
            let kinds: &[&str] = if ctor.ends_with("ToUnit") {
                &["visualunit", "string", "string"]
            } else if ctor == "libNtve_gf_AttachModelToActor" && !params.is_empty() {
                host = format!("{},", params.remove(0));
                &["string", "string"]
            } else {
                &["string", "point"]
            };
            let inputs = kinds
                .iter()
                .enumerate()
                .map(|(i, k)| (k.to_string(), format!("uwModel47_{line}_{i}")))
                .collect::<Vec<_>>();
            let args = inputs
                .iter()
                .map(|p| p.1.as_str())
                .collect::<Vec<_>>()
                .join(",");
            let call = format!("{ctor}({host}{args});");
            let target = row(lines, line)?;
            *target = setup(target, &ctor, &inputs, &params, &call)?;
            if !choices.is_empty() {
                let size = extent(shape).ok_or("incomplete indexed visual constructor")?;
                let slots = choices.iter().map(|c| c.2).collect::<HashSet<_>>();
                // Accept the full array or an unused sentinel at index zero.
                if slots.len() != choices.len()
                    || size > 64
                    || !(0..=1).any(|start| {
                        slots.len() == size.saturating_sub(start)
                            && (start..size).all(|i| slots.contains(&i))
                    })
                {
                    return Err("incomplete indexed visual constructor".into());
                }
                for (site, values, _) in choices.iter().skip(1) {
                    let target = row(lines, *site)?;
                    *target = setup(target, &ctor, &inputs, values, &call)?;
                }
            }
            let mut variant = Variant { line, inputs, call };
            annotate(lines, &var, &mut variant, before, false)?;
            annotate(lines, &var, &mut variant, post, true)?;
            if assignment != 0 {
                let statement = row(lines, assignment)?;
                self.indexed(statement, &base, shape, &var, &variant)?;
                if !choices.is_empty() {
                    statement.push_str(&format!("\n{}=null;", variant.inputs[1].1))
                }
            } else {
                self.slot(&var).variants.push(variant)
            }
        }
        Ok(())
    }

    pub(super) fn offsets(
        &mut self,
        lines: &mut [String],
        live: &HashSet<String>,
        shapes: &Shapes,
        json: &str,
    ) -> Result<(), String> {
        let groups: Vec<(String, Vec<Binding>)> =
            serde_json::from_str(json).map_err(|e| e.to_string())?;
        for (base, events) in groups {
            let Some(shape) = shapes
                .get(&base)
                .filter(|s| live.contains(&base) && extent(s).is_some())
            else {
                continue;
            };
            if self
                .order
                .iter()
                .any(|key| key.starts_with(&format!("{base}[")))
            {
                return Err("ambiguous actor identity".into());
            }
            let slots = indices(shape)?;
            let key = format!(
                "uwModel47_named{}",
                events.first().ok_or("empty actor binding")?.0
            );
            let color = format!("{key}Color");
            self.locals.extend([
                format!("int{shape} {key};"),
                format!("string{shape} {color};"),
            ]);
            for (line, index, event, payload, lookup, statement) in events {
                if row(lines, line)?.trim() != statement {
                    return Err("ambiguous named actor statement".into());
                }
                let sub = format!("[{index}]");
                let stamp = format!("{key}{sub}");
                let tint = format!("{color}{sub}");
                if event == "create" {
                    if !slots.contains(&sub)
                        || row(lines, line - 1)?.trim() != format!("{payload};")
                    {
                        return Err("invalid named actor factory".into());
                    }
                    let var = format!("{base}{sub}");
                    if !self.models.contains_key(&var) {
                        self.cells.extend([
                            ("int".into(), stamp.clone()),
                            ("string".into(), tint.clone()),
                        ]);
                        self.slot(&var).named = Some(Named {
                            key: stamp.clone(),
                            color: tint.clone(),
                            choices: vec![],
                        })
                    }
                    self.slot(&var)
                        .named
                        .as_mut()
                        .ok_or("ambiguous actor identity")?
                        .choices
                        .push((line, payload, lookup));
                    let target = row(lines, line)?;
                    target.push('\n');
                    target.push_str(
                        &PARTS["named"]
                            .replace("$key", &stamp)
                            .replace("$line", &line.to_string())
                            .replace("$color", &tint),
                    )
                } else if payload == "\"Destroy Immediate\"" {
                    row(lines, line)?.push_str(&format!("\n{stamp}=0;"))
                } else {
                    row(lines, line)?.push_str(&format!("\n{tint}={payload};"))
                }
            }
        }
        Ok(())
    }
}
