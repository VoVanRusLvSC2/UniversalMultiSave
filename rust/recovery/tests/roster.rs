#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn conditional_roster_rolls_back_without_duplicate_click_targets() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/RosterCheck60.galaxy"),
        &["UMSF60_Button", "UMSF60_Cell", "UMSF60_Window"],
    );
    let mut factory = include_str!("../../../src/ums_scenario/galaxy/Roster60.galaxy").to_string();
    for (name, value) in [
        ("@key", "Case"),
        ("@axis", "i"),
        ("@owner", "panel"),
        ("@button", "rows"),
        ("@width", "5"),
        ("@low", "1"),
        ("@high", "3"),
        ("@dialog", "makeDialog();"),
        ("@create", "makeButton(i);"),
        ("@claim", "rows[i]=DialogControlLastCreated();"),
        ("@local", ""),
        ("@image", ""),
        ("@style", ""),
        ("@step", ""),
        ("@observe", "observe(rows[i],i);"),
    ] {
        factory = factory.replace(name, value);
    }
    galaxy_functions::append(
        &mut script,
        &factory,
        &[
            "UMSF60_BuildCase",
            "UMSF60_ClearCase",
            "UMSF60_IntactCase",
            "UMSF60_EnsureCase",
        ],
    );
    script.push_str(include_str!("roster.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
