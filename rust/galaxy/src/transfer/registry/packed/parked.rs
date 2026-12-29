//! Match a pre-wait constructor to the worker that publishes its handle.
//! Reuse the same proof at compile time and after unpacking.
use super::{
    calls::{endpoints, lex, locate},
    workers::{count, Bodies},
};
type Check<T> = Result<T, String>;
pub type Question = (String, String, String, String);

fn unique_sequence(body: &[&str], steps: &[String]) -> Check<bool> {
    let mut next = 0;
    for step in steps {
        let Some(at) = locate(body, step)? else {
            return Ok(false);
        };
        if at < next || count(body, step)? != 1 {
            return Ok(false);
        }
        next = at + lex(step)?.len();
    }
    Ok(true)
}

pub(super) fn proof(
    words: &[&str],
    index: &Bodies,
    trigger: &str,
    step: &str,
    field: &str,
    ctor: &str,
) -> Check<Option<String>> {
    let mut found = None;
    for (&name, range) in &index.ranges {
        let Some(owner) = name
            .strip_prefix("UMSW_Run")
            .filter(|s| s.parse::<usize>().is_ok())
        else {
            continue;
        };
        if range.is_none() {
            // An ambiguous worker cannot prove ownership at planning time.
            // A packed claim still requires a positive match during verification.
            return Ok(None);
        }
        let body = index.get(name)?;
        if !body.contains(&"uwHandoffNew") {
            continue;
        }
        let steps=[
          format!("uwHandoffNew={ctor};"),
          format!("if(uwPc=={step}){{uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;"),
          format!("uwSlot=UMSW_Park({owner},{step},uwDelay,{trigger});"),
          "uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=false;".into(),
          "if(!UMSW_Sleep(uwSlot,uwDelay)){return true;}if(uwSlot>0){uwHandoff[uwSlot]=0;}".into(),
          format!("if(uwHandoffResume){{{field}=uwHandoffNew;uwHandoffResume=false;}}else{{{field}=DialogLastCreated();}}"),
        ];
        if unique_sequence(body, &steps)? && found.replace(owner).is_some() {
            return Ok(None);
        }
    }
    let Some(owner) = found else { return Ok(None) };
    let case = galaxy!("StageHandoffCase")
        .replace("@pc", step)
        .replace("@invalid", "false")
        .replace("@child", "false")
        .replace("@create", ctor);
    let stage = galaxy!("StageHandoffOwner")
        .replace("@owner", owner)
        .replace("@cases", &case);
    let dispatch = format!("if(owner=={owner}){{return UMSW_StageUI{owner}(i,step);}}");
    for code in [&stage, &dispatch, galaxy!("StageHandoffLoad")] {
        if count(words, code)? != 1 {
            return Ok(None);
        }
    }
    Ok(Some(owner.into()))
}

pub fn workers(source: &str, questions: Vec<Question>) -> Check<Vec<Option<String>>> {
    let words = lex(source)?;
    let index = Bodies::new(&words, &endpoints(&words)?);
    questions
        .iter()
        .map(|(trigger, step, field, ctor)| proof(&words, &index, trigger, step, field, ctor))
        .collect()
}
