//! Bound the size of generated Galaxy functions. Each continuation is the
//! last statement in its caller. A return inside a part therefore exits the
//! entire phase, including on an error, without a shared mutable cursor.
use crate::{calls::Syntax, packed, source::ScalarText, Kind};

const PREFIX: &str = "UMSF_Part_";
// Conservative source budgets, not a bytecode-size estimate. Leave space
// for the last complete loop, nested conditions and generated arguments.
const LIMIT: usize = 12_000;
const TARGET: usize = 5_600;
const PHASES: [&str; 6] = [
    "UMS_AutoRefresh",
    "UMS_AutoSave",
    "UMS_AutoRestore",
    "UMS_AutoPrepareFields",
    "UMSX_Prepare",
    "UMS_AutoCheckFields",
];

struct Code<'a> {
    text: ScalarText<'a>,
    syntax: Syntax<'a>,
    words: Vec<&'a str>,
}

impl<'a> Code<'a> {
    fn new(source: &'a str) -> Result<Self, String> {
        let syntax = Syntax::parse(source)?;
        let words = syntax.items.iter().map(|t| t.text).collect();
        Ok(Self {
            text: ScalarText::new(source),
            syntax,
            words,
        })
    }
    fn byte(&self, n: usize) -> usize {
        self.text.byte(self.syntax.items[n].start)
    }
    fn after(&self, n: usize) -> usize {
        self.text.byte(self.syntax.items[n].end)
    }
    fn definitions(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        self.words.windows(3).enumerate().filter_map(|(start, w)| {
            if !matches!(w[0], "bool" | "void") || w[2] != "(" || !PHASES.contains(&w[1]) {
                return None;
            }
            let open = self.syntax.closes[start + 2] + 1;
            (self.words.get(open) == Some(&"{")).then(|| (start, open, self.syntax.closes[open]))
        })
    }

    fn emit(&self, src: &str, start: usize, open: usize, end: usize) -> Result<String, String> {
        let w = &self.words;
        let phase = w[start + 1];
        let result = w[start];
        let mut args = Vec::new();
        let mut params = Vec::new();
        let mut add = |i: usize| -> Result<(), String> {
            if !matches!(
                w[i],
                "string" | "int" | "bool" | "fixed" | "color" | "soundlink"
            ) || self.syntax.items[i + 1].kind != Kind::Name
                || args.contains(&w[i + 1])
            {
                return Err(format!("Invalid phase local in {phase}"));
            }
            params.push(format!("{} {}", w[i], w[i + 1]));
            args.push(w[i + 1]);
            Ok(())
        };
        let mut i = start + 3;
        while i < open - 1 {
            add(i)?;
            if !matches!(w[i + 2], "," | ")") {
                return Err(format!("Invalid phase parameters in {phase}"));
            }
            i += 3;
        }
        let mut j = open + 1;
        while matches!(
            w[j],
            "string" | "int" | "bool" | "fixed" | "color" | "soundlink"
        ) {
            add(j)?;
            if !matches!(w[j + 2], "=" | ";") {
                return Err(format!("Unsupported phase declaration in {phase}"));
            }
            j += w[j..end]
                .iter()
                .position(|v| *v == ";")
                .ok_or("Missing phase local terminator")?
                + 1;
        }
        let mut cuts = vec![j];
        while j < end {
            // Only split *before* a complete outer statement. Skip whole
            // nested blocks and never detach an else from its condition.
            if j - cuts[cuts.len() - 1] >= TARGET
                && !matches!(w[j], "else" | "return")
                && end - j > 400
            {
                cuts.push(j);
            }
            if matches!(
                w[j],
                "int" | "bool" | "fixed" | "string" | "soundlink" | "color"
            ) {
                return Err(format!("Late phase declaration in {phase}"));
            }
            if w[j] == "else" {
                j += 1;
            }
            if matches!(w[j], "if" | "while" | "for") && w.get(j + 1) == Some(&"(") {
                j = self.syntax.closes[j + 1] + 1;
            }
            if w[j] == "{" {
                j = self.syntax.closes[j] + 1;
            } else {
                if j >= end {
                    return Err(format!("Incomplete phase statement in {phase}"));
                }
                j += w[j..end]
                    .iter()
                    .position(|v| *v == ";")
                    .ok_or("Missing phase terminator")?
                    + 1;
            }
        }
        let args = args.join(",");
        let params = params.join(",");
        let mut code = String::new();
        for n in (0..cuts.len()).rev() {
            let a = cuts[n];
            let b = cuts.get(n + 1).copied().unwrap_or(end);
            if b - a > LIMIT {
                return Err(format!("Oversized indivisible statement in {phase}"));
            }
            if n == 0 {
                code.push_str(&src[self.byte(start)..self.byte(a)]);
            } else {
                code.push_str(&format!("{result} {PREFIX}{phase}_{n}({params}) {{\n    "));
            }
            code.push_str(&src[self.byte(a)..self.byte(b)]);
            if b != end {
                let ret = if result == "bool" { "return " } else { "" };
                code.push_str(&format!("{ret}{PREFIX}{phase}_{}({args});\n", n + 1));
            }
            code.push('}');
            if n != 0 {
                code.push('\n');
            }
        }
        Ok(code)
    }
}

pub fn split(source: &str) -> Result<String, String> {
    if source.contains(PREFIX) {
        return Err("Reserved phase continuation name".into());
    }
    if source.len() < LIMIT {
        return Ok(source.into());
    }
    let code = Code::new(source)?;
    let mut out = source.to_owned();
    let mut edits = Vec::new();
    for (start, open, end) in code.definitions() {
        if end - open > LIMIT {
            edits.push((
                code.byte(start)..code.after(end),
                code.emit(source, start, open, end)?,
            ));
        }
    }
    for (span, replacement) in edits.into_iter().rev() {
        out.replace_range(span, &replacement)
    }
    Ok(out)
}

// Rebuild the logical phase only if all definitions, argument order, tail
// calls and return paths exactly reproduce the delivered token stream.
pub fn checked(source: &str) -> Result<std::borrow::Cow<'_, str>, String> {
    if !source.contains(PREFIX) {
        return Ok(source.into());
    }
    let code = Code::new(source)?;
    let w = &code.words;
    let mut out = source.to_owned();
    let mut edits = Vec::new();
    for (start, _, end) in code.definitions() {
        let mut head = start;
        let mut left = start;
        let mut right = end;
        let mut n = 1;
        let mut body = String::new();
        while head > 0 && w[head - 1] == "}" {
            let brace = code.syntax.closes[head - 1];
            if brace < 4 || w[brace - 1] != ")" {
                break;
            }
            let param = code.syntax.closes[brace - 1];
            let name = format!("{PREFIX}{}_{n}", w[start + 1]);
            if param < 2 || w[param - 1] != name {
                break;
            }
            if right < 3 || w[right - 1] != ";" || w[right - 2] != ")" {
                return Err("Missing phase tail".into());
            }
            let call = code.syntax.closes[right - 2];
            if call <= left + 1 || w[call - 1] != name {
                return Err("Wrong phase tail".into());
            }
            let cut = call - 1 - usize::from(w[start] == "bool");
            if cut <= left {
                return Err("Invalid phase continuation".into());
            }
            body.push_str(&source[code.byte(left)..code.byte(cut)]);
            body.push('\n');
            left = brace + 1;
            right = head - 1;
            head = param - 2;
            n += 1;
        }
        if n > 1 {
            if left > right {
                return Err("Invalid phase part".into());
            }
            body.push_str(&source[code.byte(left)..code.after(right)]);
            let physical = &source[code.byte(head)..code.after(end)];
            if packed::tokens(&split(&body)?)? != packed::tokens(physical)? {
                return Err(format!("Invalid phase chain {}", w[start + 1]));
            }
            edits.push((code.byte(head)..code.after(end), body));
        }
    }
    for (span, replacement) in edits.into_iter().rev() {
        out.replace_range(span, &replacement)
    }
    if out.contains(PREFIX) {
        return Err("Unmatched phase continuation".into());
    }
    Ok(out.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_phases_preserve_order_locals_returns_and_branches() {
        let chunk = "i=0;while(i<3){if(i==2){return false;}else{Write(k,i);}i+=1;}\n";
        let original=format!("// текст\nbool UMS_AutoCheckFields(bool c,bool r){{string k; int i=0; if(!r){{return true;}}\n{}return true;}}",chunk.repeat(900));
        let result = split(&original).unwrap();
        assert!(result.contains("return UMSF_Part_UMS_AutoCheckFields_2(c,r,k,i);"));
        assert_eq!(
            packed::tokens(&checked(&result).unwrap()).unwrap(),
            packed::tokens(&original).unwrap()
        );
        for (old, new) in [
            ("(c,r,k,i);", "(r,c,k,i);"),
            ("return UMSF_Part_", "UMSF_Part_"),
            ("Fields_2(", "Fields_3("),
            ("string k,int i", "string k,int j"),
        ] {
            assert!(result.contains(old));
            assert!(checked(&result.replacen(old, new, 1)).is_err(), "{old}");
        }
        assert!(checked(&(result + "void Other(){ UMSF_Part_UMS_AutoCheckFields_1(); }")).is_err());
    }
    #[test]
    fn no_rewrite_of_short_or_author_functions() {
        let original = format!(
            "void UMS_AutoSave(){{Put();}}\nvoid User(){{{}}}",
            "Put();".repeat(4000)
        );
        assert_eq!(split(&original).unwrap(), original);
        let phase = original.replace("void User()", "void UMS_AutoRestore()");
        let output = split(&phase).unwrap();
        assert!(output.contains("UMSF_Part_UMS_AutoRestore_1();"));
        assert_eq!(
            packed::tokens(&checked(&output).unwrap()).unwrap(),
            packed::tokens(&phase).unwrap()
        );
    }
}
