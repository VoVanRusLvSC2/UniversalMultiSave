#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn film_references_follow_lifetime_across_retirement_and_id_reuse() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/Cinematics.galaxy"),
        &[
            "UMS_FilmSlot",
            "UMS_FilmHandle",
            "UMS_FilmRelease",
            "UMS_FilmTrack",
            "UMS_FilmOpen",
            "UMS_FilmTime",
            "UMS_FilmSetTime",
            "UMS_FilmShow",
            "UMS_FilmSave",
            "UMS_FilmRestore",
            "UMSF61_Bind",
            "UMSF61_Current",
            "UMSF61_Publish",
            "UMSF61_Record",
            "UMSF61_Matches",
        ],
    );
    script.push_str(include_str!("films.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
