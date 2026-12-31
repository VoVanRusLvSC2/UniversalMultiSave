//! Execute the bank and playback logic with silent, synthetic sound handles.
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
    ] {
        let source = source.replace("\r\n", "\n");
        for name in names {
            let start = source
                .lines()
                .find(|line| {
                    !line.starts_with(' ')
                        && line.contains(&format!(" {name}("))
                        && line.ends_with('{')
                })
                .unwrap();
            let args = start.split_once('(').unwrap().1.split_once(')').unwrap().0;
            let params = args
                .split(',')
                .map(|arg| arg.split_whitespace().last().unwrap())
                .collect::<Vec<_>>()
                .join(",");
            let mut body = source
                .split_once(start)
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0
                .to_owned();
            for ty in [
                "string",
                "bool",
                "fixed",
                "int",
                "unit",
                "playergroup",
                "point",
                "sound",
            ] {
                body = body.replace(&format!("    {ty} "), "    let ");
            }
            script.push_str(&format!("function {name}({params}) {{{body}\n}}\n"));
        }
    }
    script.push_str(include_str!("owned_voices.js"));
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
