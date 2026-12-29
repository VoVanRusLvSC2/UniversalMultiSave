//! Structural rewrites for presentation actions. Work on original token
//! ranges so nested expressions, string literals and comments stay intact.
use crate::{calls::Syntax, source::ScalarText, Kind};
use std::collections::HashSet;
pub mod actors;
pub mod doodads;
pub mod gui;
pub mod journal;
pub mod leaves;
pub mod replay;

pub fn transparent_reset() -> &'static str {
    galaxy!("TransparentLayout49").trim()
}

type Span = (usize, usize);
type Edit = (usize, usize, String);

#[derive(Clone, Copy)]
pub enum Pass {
    Placed,
    Table,
    Animation,
    Observed,
    Orders,
}

struct Actions<'a> {
    syntax: Syntax<'a>,
    source: ScalarText<'a>,
    source_text: &'a str,
    shadowed: HashSet<&'a str>,
}

impl<'a> Actions<'a> {
    fn parse(source: &'a str) -> Result<Self, String> {
        let syntax = Syntax::fragment(source)?;
        let mut shadowed = HashSet::new();
        // Keep local declarations and all uses of a shadowed name together.
        let ts = &syntax.items;
        for i in 1..ts.len().saturating_sub(1) {
            if ts[i].kind != Kind::Name
                || ts[i + 1].text != "("
                || ts[i - 1].kind != Kind::Name
                || matches!(ts[i - 1].text, "return" | "else" | "case")
            {
                continue;
            }
            if ts
                .get(syntax.closes[i + 1] + 1)
                .is_some_and(|t| matches!(t.text, "{" | ";"))
            {
                shadowed.insert(ts[i].text);
            }
        }
        Ok(Self {
            syntax,
            source_text: source,
            source: ScalarText::new(source),
            shadowed,
        })
    }
    fn token(&self, i: usize) -> &'a str {
        self.syntax.items.get(i).map_or("", |t| t.text)
    }
    fn range(&self, (start, after): Span) -> Span {
        (
            self.syntax.items[start].start,
            self.syntax.items[after - 1].end,
        )
    }
    fn text(&self, span: Span) -> &'a str {
        let (a, b) = self.range(span);
        self.source.slice(a, b)
    }
    /// Require a complete call, not a call followed by another operator.
    fn args(&self, (start, after): Span, name: &str) -> Option<Vec<Span>> {
        if self.token(start) != name
            || self.token(start + 1) != "("
            || self.syntax.closes[start + 1] + 1 != after
            || self.shadowed.contains(name)
        {
            return None;
        }
        let mut out = Vec::new();
        let mut i = start + 2;
        let mut first = i;
        while i < after - 1 {
            if self.token(i) == "," {
                if i == first {
                    return None;
                }
                out.push((first, i));
                first = i + 1;
            }
            i = self.syntax.closes[i].max(i) + 1;
        }
        if first < i {
            out.push((first, i))
        } else if !out.is_empty() {
            return None;
        }
        Some(out)
    }
    fn single(&self, span: Span, name: &str) -> Option<Span> {
        let args = self.args(span, name)?;
        (args.len() == 1).then(|| args[0])
    }

    fn table(&self, args: &[Span], edits: &mut Vec<Edit>) {
        let [global, key, _] = args else { return };
        if self.text(*global) != "true"
            || self.text(*key).starts_with("\"UMS")
            || (self.token(key.0) == "UMSX_TableKey"
                && self.token(key.0 + 1) == "("
                && self.syntax.closes[key.0 + 1] + 1 == key.1)
        {
            return;
        }
        let (a, b) = self.range(*key);
        edits.push((a, a, "UMSX_TableKey(".into()));
        edits.push((b, b, ")".into()));
    }

    fn animation(&self, i: usize, verb: &str, args: &[Span], edits: &mut Vec<Edit>) {
        if !matches!(
            verb,
            "PlayAnimation"
                | "ClearAnimation"
                | "SetAnimationTimeScale"
                | "SetAnimationTime"
                | "SetAnimationDuration"
                | "SetAnimationCompletion"
                | "TurnAnimationPropertiesOn"
                | "TurnAnimationPropertiesOnWithBlendInOut"
                | "TurnAnimationPropertiesOff"
                | "TurnAllAnimationPropertiesOff"
        ) {
            return;
        }
        let Some(&actor) = args.first() else { return };
        let unit = if let Some(unit) = self.single(actor, "libNtve_gf_MainActorofUnit") {
            unit
        } else {
            let Some(scope) = self.args(actor, "ActorFromScope") else {
                return;
            };
            let [from, name] = scope.as_slice() else {
                return;
            };
            if self.text(*name) != "\"::Main\"" {
                return;
            }
            let Some(unit) = self.single(*from, "ActorScopeFromUnit") else {
                return;
            };
            unit
        };
        let ts = &self.syntax.items;
        let start = ts[i].start;
        let prefix = ts[unit.0 - 1].end;
        let suffix = ts[unit.1].start;
        let end = ts[actor.1 - 1].end;
        if comment(self.source.slice(start, prefix)) || comment(self.source.slice(suffix, end)) {
            // Remove wrapper tokens individually. Trivia inside the wrappers
            // may contain editor annotations or commented-out example code.
            edits.push((start, ts[i].end, format!("UMSX_{verb}")));
            for t in ts[actor.0..unit.0].iter().chain(&ts[unit.1..actor.1]) {
                edits.push((t.start, t.end, String::new()));
            }
        } else {
            edits.push((start, prefix, format!("UMSX_{verb}(")));
            edits.push((suffix, end, String::new()));
        }
    }

    fn simple_place(&self, span: Span) -> bool {
        self.syntax.items[span.0..span.1].iter().all(|t| {
            matches!(t.kind, Kind::Name | Kind::Number) || matches!(t.text, "." | "[" | "]")
        })
    }
    fn order(&self, span: Span, name: &str, args: &[Span]) -> Option<String> {
        let [who, order, queue] = args else {
            return None;
        };
        let group = name == "UnitGroupIssueOrder";
        if (!group && who.1 != who.0 + 1)
            || !self.simple_place(*who)
            || queue.1 != queue.0 + 1
            || !self.text(*queue).starts_with("c_orderQueue")
        {
            return None;
        }
        let owner = self.text(*who);
        let mode = self.text(*queue);
        let (cmd, target) = if let Some(cmd) = self.single(*order, "Order") {
            if group {
                return None;
            }
            (cmd, None)
        } else {
            let parts = self.args(*order, "OrderTargetingPoint")?;
            let [cmd, point] = parts.as_slice() else {
                return None;
            };
            let unit = self.single(*point, "UnitGetPosition")?;
            self.args(unit, "UnitGroupRandomUnit")?;
            (*cmd, Some(unit))
        };
        let ability = self.args(cmd, "AbilityCommand")?;
        let [id, n] = ability.as_slice() else {
            return None;
        };
        let (literal, index) = (self.text(*id), self.text(*n));
        let code = literal.strip_prefix('"')?.strip_suffix('"')?;
        if code.is_empty()
            || !code.chars().all(crate::word)
            || !index.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let mut output = if let Some(unit) = target {
            let wrapper = if group {
                "UMSX_GroupOrderAtUnit"
            } else {
                "UMSX_OrderAtUnit"
            };
            format!(
                "{wrapper}({owner},{},{},{mode})",
                self.text(cmd),
                self.text(unit)
            )
        } else {
            format!("UMSX_IssueSimple({owner},{literal},{index},{mode})")
        };
        if comment(self.text(span)) {
            return None;
        }
        output.push(';');
        Some(output)
    }

    fn standalone(&self, span: Span, name: &str, args: &[Span], edits: &mut Vec<Edit>) {
        let (i, after) = span;
        if self.token(after) != ";"
            || (i > 0 && !matches!(self.token(i - 1), "{" | "}" | ";" | ":"))
        {
            return;
        }
        let (start, end) = self.range(span);
        let source = self.source.slice(0, start);
        let line = source.rsplit('\n').next().unwrap();
        if !line.trim().is_empty() {
            return;
        }
        // Never drop a comment between the statement and its terminator.
        let stop = self.syntax.items[after].end;
        if comment(self.source.slice(end, stop)) {
            return;
        }
        if name == "CameraPan" {
            let [player, position, _, _, _, _] = args else {
                return;
            };
            let Some(unit) = self.single(*position, "UnitGetPosition") else {
                return;
            };
            if player.1 != player.0 + 1
                || !self.simple_place(unit)
                || comment(self.source.slice(start, self.range(*position).1))
            {
                return;
            }
            edits.push((
                start,
                self.range(*position).1,
                format!("UMSX_PanToUnit({},{}", self.text(*player), self.text(unit)),
            ));
        } else if let Some(value) = self.order(span, name, args) {
            edits.push((start, stop, value));
        }
    }

    fn rewrite(&self, pass: Pass) -> Result<String, String> {
        let mut edits = Vec::new();
        let items = &self.syntax.items;
        for (i, t) in items.iter().enumerate() {
            if t.kind != Kind::Name
                || self.token(i + 1) != "("
                || (i > 0 && self.token(i - 1) == ".")
            {
                continue;
            }
            let name = t.text;
            let interested = match pass {
                Pass::Placed => name == "UnitFromId",
                Pass::Animation => name.starts_with("libNtve_gf_"),
                Pass::Table => name.starts_with("DataTableSet"),
                Pass::Observed => {
                    name.starts_with("DataTableSet") || name.starts_with("libNtve_gf_")
                }
                Pass::Orders => {
                    matches!(name, "CameraPan" | "UnitIssueOrder" | "UnitGroupIssueOrder")
                }
            };
            if !interested {
                continue;
            }
            let span = (i, self.syntax.closes[i + 1] + 1);
            let Some(args) = self.args(span, name) else {
                continue;
            };
            if name == "UnitFromId" {
                if matches!(args.as_slice(),[arg] if self.text(*arg).bytes().all(|b|b.is_ascii_digit()))
                {
                    edits.push((t.start, t.end, "UMS_Placed".into()));
                }
            } else if name.starts_with("DataTableSet") {
                self.table(&args, &mut edits);
            } else if let Some(verb) = name.strip_prefix("libNtve_gf_") {
                self.animation(i, verb, &args, &mut edits);
            } else {
                self.standalone(span, name, &args, &mut edits);
            }
        }
        let mut cursor = 0;
        let mut output = String::new();
        edits.sort_unstable();
        for (start, end, value) in edits {
            if start < cursor {
                return Err("Overlapping presentation edits".into());
            }
            output.push_str(self.source.slice(cursor, start));
            output.push_str(&value);
            cursor = end;
        }
        output.push_str(&self.source_text[self.source.byte(cursor)..]);
        Ok(output)
    }
}

fn comment(text: &str) -> bool {
    text.contains("//") || text.contains("/*")
}

pub fn rewrite(source: &str, pass: Pass) -> Result<String, String> {
    let tables = source.contains("DataTableSet");
    let actors = source.contains("MainActorofUnit") || source.contains("ActorScopeFromUnit");
    if matches!(pass, Pass::Observed) {
        // Resolve inner expressions before projecting the enclosing command.
        let prepared = if tables || actors {
            Actions::parse(source)?.rewrite(pass)?
        } else {
            source.to_owned()
        };
        if prepared.contains("IssueOrder") || prepared.contains("CameraPan") {
            return Actions::parse(&prepared)?.rewrite(Pass::Orders);
        }
        return Ok(prepared);
    }
    if matches!(pass, Pass::Placed) && !source.contains("UnitFromId")
        || matches!(pass, Pass::Table) && !tables
        || matches!(pass, Pass::Animation) && !actors
    {
        return Ok(source.to_owned());
    }
    Actions::parse(source)?.rewrite(pass)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comment_and_quoted_examples_survive_across_gui_fragments() {
        let text="} else { // UnitFromId(7)\nF(\"UnitFromId(7)\", UnitFromId /* id */ (7), UnitFromId(i));";
        assert_eq!(
            rewrite(text, Pass::Placed).unwrap(),
            text.replace("UnitFromId /*", "UMS_Placed /*")
        );
    }
    #[test]
    fn scope_animation_targets_only_the_main_actor() {
        let source = r#"F(libNtve_gf_ClearAnimation(ActorFromScope(ActorScopeFromUnit(Get(i, Next())), "::Main"), "Base"));"#;
        assert_eq!(
            rewrite(source, Pass::Animation).unwrap(),
            r#"F(UMSX_ClearAnimation(Get(i, Next()), "Base"));"#
        );
        let other = source.replace("::Main", "::Other");
        assert_eq!(rewrite(&other, Pass::Animation).unwrap(), other);
    }
    #[test]
    fn preserve_authored_comments_and_evaluate_the_subject_once() {
        let source =
            r#"libNtve_gf_PlayAnimation(/*keep*/ libNtve_gf_MainActorofUnit(Get()), "A", speed);"#;
        assert_eq!(
            rewrite(source, Pass::Observed).unwrap(),
            r#"UMSX_PlayAnimation(/*keep*/ Get(), "A", speed);"#
        );
    }
    #[test]
    fn direct_order_only_and_no_local_override() {
        let source = r#"UnitIssueOrder(x, Order(AbilityCommand("Move", 0)), c_orderQueueReplace);"#;
        assert_eq!(
            rewrite(source, Pass::Observed).unwrap(),
            r#"UMSX_IssueSimple(x,"Move",0,c_orderQueueReplace);"#
        );
        let shadow = format!("void Order(int a){{}}\n{source}");
        assert_eq!(rewrite(&shadow, Pass::Observed).unwrap(), shadow);
        let nested = format!("return\n{source}");
        assert_eq!(rewrite(&nested, Pass::Observed).unwrap(), nested);
    }
    #[test]
    fn generated_order_spacing_preserves_the_original_operands() {
        let source = r#"    UnitIssueOrder( target, Order(AbilityCommand("SetMode", 3)), c_orderQueueAddToEnd);"#;
        let expected = r#"    UMSX_IssueSimple(target,"SetMode",3,c_orderQueueAddToEnd);"#;
        let actual = rewrite(source, Pass::Observed).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(rewrite(&actual, Pass::Observed).unwrap(), actual);
        let dynamic = source.replace(" target,", " PickNext(),");
        assert_eq!(rewrite(&dynamic, Pass::Observed).unwrap(), dynamic);
    }
    #[test]
    fn pan_keeps_nested_tail_and_does_not_consume_adjacent_statements() {
        let source = "CameraPan(p, UnitGetPosition(gv_hero[i]), D(), S(), 2.0, true); Run();";
        assert_eq!(
            rewrite(source, Pass::Observed).unwrap(),
            "UMSX_PanToUnit(p,gv_hero[i], D(), S(), 2.0, true); Run();"
        );
    }
}
