use super::*;

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with(|c: char| c.is_ascii_digit())
        && value.chars().all(crate::word)
}

impl Plan {
    pub(super) fn cleanup(&mut self, source: &str) -> Result<String, String> {
        let mut lines = source.lines().map(String::from).collect::<Vec<_>>();
        let syntax = Syntax::parse(source)?;
        for call in syntax
            .calls("UMSW47_CleanupOwner")
            .filter(|c| c.name == "UMSW47_CleanupOwner")
        {
            let text = row(&mut lines, call.line)?;
            let name = text.split('=').next().unwrap().trim().to_owned();
            if !identifier(&name) || self.models.contains_key(&name) {
                return Err("invalid private effect binding".into());
            }
            let prefix = format!("uwVisual47_{}", call.line - 1);
            let asset = format!("{prefix}Asset");
            let point = format!("{prefix}Point");
            let fill = |key: &str| {
                PARTS[key]
                    .replace("$asset", &asset)
                    .replace("$point", &point)
            };
            text.push('\n');
            text.push_str(&fill("cleanup"));
            self.add(
                &name,
                call.line,
                vec![
                    ("string".into(), asset.clone()),
                    ("point".into(), point.clone()),
                ],
                fill("recreate"),
            );
        }
        Ok(lines.join("\n"))
    }

    pub(super) fn timed(&mut self, source: &str, factories: &Timed) -> Result<String, String> {
        let reads = live(source)?;
        let syntax = Syntax::parse(source)?;
        let mut lines = source.lines().map(String::from).collect::<Vec<_>>();
        let text = ScalarText::new(source);
        let mut messages = HashMap::<&str, Vec<_>>::new();
        for call in syntax
            .calls("ActorSend")
            .filter(|c| c.name == "ActorSend" && c.spans.len() == 2)
        {
            let (a, b) = call.spans[0];
            messages.entry(text.slice(a, b)).or_default().push(call);
        }
        for call in syntax.calls("") {
            let Some((types, lifetime)) = factories.get(call.name) else {
                continue;
            };
            let line = row(&mut lines, call.line)?;
            let Some((lhs, rhs)) = line.split_once('=') else {
                continue;
            };
            let var = lhs.trim().to_owned();
            if !identifier(&var) || !reads.contains(&var) {
                continue;
            }
            if self.models.contains_key(&var)
                || types.len() != call.spans.len()
                || *lifetime >= types.len()
                || rhs.trim().strip_suffix(';') != Some(text.slice(call.start, call.end))
            {
                return Err("ambiguous time-limited visual origin".into());
            }
            let prefix = format!("uwClocked47_{}_", call.line);
            let deadline = format!("{prefix}until");
            let last = format!("{prefix}last");
            let mut cells = vec![];
            let mut args = vec![];
            let mut capture = vec![];
            for (i, (a, b)) in call.spans.iter().copied().enumerate() {
                let value = text.slice(a, b);
                if !identifier(value) {
                    return Err("time-limited effect requires stable inputs".into());
                }
                let name = format!("{prefix}{i}");
                cells.push((types[i].clone(), name.clone()));
                capture.push(format!("{name}={value};"));
                args.push(name);
            }
            let (a, b) = call.spans[*lifetime];
            capture.push(
                PARTS["capture"]
                    .replace("$deadline", &deadline)
                    .replace("$last", &last)
                    .replace("$lifetime", text.slice(a, b)),
            );
            capture.push(std::mem::take(line));
            *line = capture.join("\n");
            for msg in messages.get(var.as_str()).into_iter().flatten() {
                let (a, b) = msg.spans[1];
                let expression = text.slice(a, b);
                let mut words = tokens(expression).flatten().skip_while(|t| t.text == "(");
                if msg.line <= call.line
                    || !words
                        .next()
                        .is_some_and(|t| t.text.starts_with("\"SetScale "))
                {
                    return Err("unclassified effect state".into());
                }
                let target = row(&mut lines, msg.line)?;
                if target.trim().strip_suffix(';') != Some(text.slice(msg.start, msg.end)) {
                    return Err("nested visual message".into());
                }
                *target = format!("{last}={expression};\nActorSend({var},{last});")
            }
            args[*lifetime] = PARTS["clock"].replace("$deadline", &deadline);
            let recipe = PARTS["timed"]
                .replace("$last", &last)
                .replace("$factory", call.name)
                .replace("$args", &args.join(","));
            cells.extend([("until".into(), deadline), ("string".into(), last)]);
            self.add(&var, call.line, cells, recipe);
        }
        Ok(lines.join("\n"))
    }
}
