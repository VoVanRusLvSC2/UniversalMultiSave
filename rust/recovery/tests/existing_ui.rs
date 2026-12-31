#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn existing_ui_identity_survives_reload_but_not_id_reuse() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/ExistingWidget50.galaxy"),
        &[
            "UMSF59_Generation",
            "UMSF59_WindowStamp",
            "UMSF59_Binding",
            "UMSF50_ExistingWindow",
            "UMSF50_Existing",
        ],
    );
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/mod/tracked/DialogControls.galaxy"),
        &[
            "UMSX_DialogDestroy",
            "UMSX_DialogDestroyAll",
            "UMSX_LayoutParent",
        ],
    );
    script.push_str(include_str!("existing_ui.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
