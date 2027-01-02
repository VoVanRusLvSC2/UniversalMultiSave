//! Run the actual actor registry, serialization, replay and release routines.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn rollback_before_and_after_removal() {
    let mut script = String::new();
    for (source, names) in [
        (
            include_str!("../../../src/ums_scenario/galaxy/ActorOwners.galaxy"),
            &[
                "UMSV47_Find",
                "UMSV47_Add",
                "UMSV65_Publish",
                "UMSV47_libNtve_gf_CreateActorAtPoint",
                "UMSV47_libNtve_gf_CreateModelAtPoint",
                "UMSV47_libNtve_gf_AttachActorToUnit",
                "UMSV47_libNtve_gf_AttachModelToUnit",
                "UMSV47_libNtve_gf_PlayAnimation",
                "UMSV47_CancelNamed",
                "UMSV47_Property",
                "UMSV47_RecipeProperty",
                "UMSV47_Remember",
                "UMSV47_ActorSend",
                "UMSV58_End",
                "UMSV47_libNtve_gf_KillModel",
                "UMSV58_EndModel",
            ][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/ActorState.galaxy"),
            &[
                "UMSV47_Begin",
                "UMSV47_Record",
                "UMSV47_Save",
                "UMSV47_Load",
                "UMSV47_SamePoint",
                "UMSV47_Matches",
            ][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/CleanupActors58.galaxy"),
            &["UMSV58_Capture", "UMSV58_Closed"][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/AttachedModels65.galaxy"),
            &[
                "UMSV65_Entry",
                "UMSV65_Closed",
                "UMSV65_Capture",
                "UMSV65_Load",
            ][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/SharedActors63.galaxy"),
            &[
                "UMSV63_Field",
                "UMSV63_Check",
                "UMSV63_Detach",
                "UMSV63_Finish",
            ][..],
        ),
    ] {
        galaxy_functions::append(&mut script, source, names);
    }
    script.push_str(include_str!("cleanup_actors.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
