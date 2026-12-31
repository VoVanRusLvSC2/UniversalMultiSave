//! Exercise the shipped Galaxy allocator and membership logic with new
//! session IDs, optional children, sparse publications and allocation faults.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn slot_replacement_and_sparse_clicks() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/PanelPublish75.galaxy"),
        &["UMSW75_Panel", "UMSW75_Start", "UMSW75_Publish"],
    );
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/PanelChildren75.galaxy"),
        &[
            "UMSF75_Type",
            "UMSF75_Error",
            "UMSF75_Button",
            "UMSF75_Children",
            "UMSF75_Retire",
            "UMSF75_Replace",
        ],
    );
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/PanelVariants76.galaxy"),
        &["UMSF76_Button", "UMSF76_Children", "UMSF76_Binding"],
    );
    script.push_str(include_str!("panel_children.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
