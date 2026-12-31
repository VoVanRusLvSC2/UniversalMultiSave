//! Execute the bank and playback logic with silent, synthetic sound handles.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn active_retired_and_unregistered_voices_are_distinct() {
    let mut script = String::new();
    for (source, names) in [
        (
            include_str!("../../../src/mod/tracked/Session.galaxy"),
            &[
                "UMSX_RecordSound",
                "UMSX_SoundSlot",
                "UMSX_SoundDone",
                "UMSX_SoundStop",
                "UMSX_SoundSetVolume",
                "UMSX_SoundPause",
                "UMSX_SoundPlayForPlayer",
                "UMSX_ReplayedSound",
                "UMSX_SceneIO",
            ][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/SoundReplay50.galaxy"),
            &["UMSF50_SoundState", "UMSF50_SoundAudience"][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/OwnedSound57.galaxy"),
            &[
                "UMSF57_SaveVoice",
                "UMSF57_VoiceRecord",
                "UMSF57_VoiceRestored",
            ][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/VoiceCursor73.galaxy"),
            &["UMSF73_Last"][..],
        ),
        (
            include_str!("../../../src/ums_scenario/galaxy/VoiceCursor73Restore.galaxy"),
            &["UMSF73_RestoreCursor"][..],
        ),
    ] {
        galaxy_functions::append(&mut script, source, names);
    }
    script.push_str(include_str!("owned_voices.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
