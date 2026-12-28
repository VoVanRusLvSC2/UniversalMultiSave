//! Convert an early function return to a scope exit. Every intervening
//! loop forwards the exit flag without changing ordinary break/continue.
use super::expressions::stream;
use crate::statements::{canonical, parse, Row};

pub fn scope(body: &str, target: Option<&str>, flag: &str) -> Result<String, String> {
    let rows = parse(body)?;
    if rows.is_empty() && target.is_some() {
        return Err("missing result".into());
    }
    let mut out: Vec<Row> = vec![];
    let mut ends: Vec<(usize, usize)> = vec![];
    for i in 0..=rows.len() {
        while ends.last().is_some_and(|(stop, _)| *stop == i) {
            let (_, index) = ends.pop().unwrap();
            out[index].2 = Some(out.len());
            let (header, line, _) = &out[index];
            if ["for ", "while ", "do "]
                .iter()
                .any(|key| header.starts_with(key))
            {
                let line = *line;
                out.push((format!("if ({flag})"), line, Some(out.len() + 2)));
                out.push(("break;".into(), line, None))
            }
        }
        let Some((header, line, stop)) = rows.get(i) else {
            break;
        };
        if let Some(stop) = stop {
            ends.push((*stop, out.len()));
            out.push((header.clone(), *line, None));
        } else if header == "return;" || header.starts_with("return ") {
            let value = header[6..header.len() - 1].trim();
            if value.is_empty() == target.is_some() {
                return Err("invalid helper result".into());
            }
            if let Some(var) = target {
                out.push((format!("{var} = {value};"), *line, None))
            }
            out.push((format!("{flag} = true;"), *line, None));
            out.push(("break;".into(), *line, None));
        } else {
            out.push(rows[i].clone())
        }
    }
    let text = canonical(&out)?.join("\n");
    if stream(&text)?.iter().any(|t| t.text == "return") {
        return Err("unhandled return".into());
    }
    Ok(format!(
        "{flag} = false;\nwhile (true) {{\n{text}\nbreak;\n}}"
    ))
}
