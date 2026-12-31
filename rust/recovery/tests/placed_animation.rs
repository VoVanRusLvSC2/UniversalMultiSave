//! Exercise the generated placement journal and field hooks together.
//! The actor mock records commands; it cannot observe engine interpolation.
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::presentation::doodads::{fields, Journal};

#[test]
fn revert_future_overrides_and_replay_saved_commands() {
    let journal = Journal {
        ids: [17, 31].into(),
        commands: vec![
            "c_animNameDefault, \"Open\", 0, 0".into(),
            "c_animNameDefault, \"Close\", 0, 0".into(),
        ],
        ..Default::default()
    };
    let (actions, io) = journal.emit();
    let namespace = actions
        .split("UMS.DD47.")
        .nth(1)
        .unwrap()
        .split('.')
        .next()
        .unwrap();
    let row = format!("AnimationField56\tdoodad\titems[i0].site\t2\t17,31\t2\t{namespace}\t1,2");
    let field = fields::record_code(&row).unwrap().unwrap();
    let name = field
        .body
        .lines()
        .find(|line| line.starts_with("bool UMSF56_Anim") && !line.contains("Slot("))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .split('(')
        .next()
        .unwrap();
    // Adapt declarations to QuickJS, leaving the Galaxy control flow intact.
    let mut source = format!(
        "{actions}\n{io}\n{}\nconst checkField={name};\n",
        field.body
    )
    .replace("string UMSD", "function UMSD")
    .replace("bool UMS", "function UMS")
    .replace("void UMSD", "function UMSD");
    for ty in ["string", "bool", "fixed", "int", "doodad"] {
        source = source
            .replace(&format!("({ty} "), "(")
            .replace(&format!(",{ty} "), ",")
            .replace(&format!("    {ty} "), "    let ");
    }
    source.push_str(include_str!("placed_animation.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(source).catch(&ctx).unwrap());
}
