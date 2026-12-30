//! Exercise the generated journal bodies with deterministic engine doubles.
//! This fixture runs only the emitter's own templates, never map input.
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::presentation::doodads::Journal;

#[test]
fn roundtrip_and_validate_before_messaging_the_first_actor() {
    let journal = Journal {
        ids: [5, 8].into(),
        origins: [(5, ["1".into(), "2".into()])].into(),
        moves: vec![5],
        tints: Some([(8, "10,20,30 1.0".into())].into()),
        heights: [(5, "-2".into()), (8, "0".into())].into(),
        ..Journal::default()
    };
    let (capture, restore) = journal.emit();
    let script = format!("{capture}\n{restore}");
    // Only the declaration syntax differs in this closed set of templates.
    let mut body = String::new();
    for line in script.lines() {
        let mut line = line.to_string();
        for ty in ["void", "int", "bool", "fixed", "string", "doodad", "color"] {
            if line.starts_with(&format!("{ty} ")) {
                line = line.replacen(ty, "function", 1);
                line = line.replace(&format!("({ty} "), "(");
            }
            line = line
                .replace(&format!("({ty} "), "(")
                .replace(&format!(",{ty} "), ",");
            if line.trim_start().starts_with(&format!("{ty} ")) {
                line = line.replacen(ty, "let", 1);
            }
        }
        body.push_str(&line);
        body.push('\n');
    }
    let test = include_str!("placement_roundtrip.js").replace("/* JOURNAL */", &body);
    let engine = Runtime::new().unwrap();
    let context = Context::full(&engine).unwrap();
    context.with(|ctx| ctx.eval::<(), _>(test).catch(&ctx).unwrap());
}
