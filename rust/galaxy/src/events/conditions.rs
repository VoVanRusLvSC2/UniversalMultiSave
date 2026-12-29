//! The editor emits a condition prefix before the action section of a
//! trigger callback. Only native literal lookups in that prefix can be
//! redirected. In particular, never replay a computed argument on load.
use crate::{
    calls::Syntax,
    frames::{action_section, registrations::patch},
    source::ScalarText,
    Kind,
};

pub fn rewrite(source: &str) -> Result<String, String> {
    if !source.contains("UnitFromId") {
        return Ok(source.to_owned());
    }
    let syntax = Syntax::parse(source)?;
    let tokens = &syntax.items;
    let text = ScalarText::new(source);
    let mut edits = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        let next = syntax.closes[i].max(i) + 1;
        if t.kind == Kind::Name && tokens.get(i + 1).is_some_and(|t| t.text == "(") {
            let brace = syntax.closes[i + 1] + 1;
            if tokens.get(brace).is_some_and(|t| t.text == "{") {
                if t.text == "UnitFromId" {
                    // A user function with this spelling has different semantics.
                    return Err(
                        "A local UnitFromId definition shadows the placed unit lookup".into(),
                    );
                }
                if i > 0
                    && tokens[i - 1].text == "bool"
                    && t.text.starts_with("gt_")
                    && t.text.ends_with("_Func")
                {
                    let start = tokens[brace].end;
                    let close = syntax.closes[brace];
                    let body = text.slice(start, tokens[close].start);
                    if let Some(prefix) = action_section::position(body) {
                        let end = start + prefix;
                        for row in tokens[brace + 1..close]
                            .windows(4)
                            .take_while(|r| r[3].end <= end)
                        {
                            if row[0].text == "UnitFromId"
                                && row[1].text == "("
                                && row[3].text == ")"
                                && row[2].text.bytes().all(|n| n.is_ascii_digit())
                            {
                                edits.push((row[0].start, row[0].end, "UMS_Placed".into()));
                            }
                        }
                    }
                }
            }
        }
        i = next;
    }
    patch(source, edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_rewrites_to_literal_arguments_in_callback_prefixes() {
        let code = r#"void Init(){UnitFromId(45);}
  bool gt_Entry_Func(
    bool testConds, bool runActions) {
    string s="🎯 // Actions UnitFromId(21)";
    /* UnitFromId(43) */
    if(testConds){
        // Actions
        See(UnitFromId (/*id*/ 13));
        See(UnitFromId(Next()));
    }
    // Actions
    See(UnitFromId(14));
}"#;
        let expected = code.replace("UnitFromId (", "UMS_Placed (");
        assert_eq!(rewrite(code).unwrap(), expected);
        assert_eq!(rewrite(&expected).unwrap(), expected);
    }
}
