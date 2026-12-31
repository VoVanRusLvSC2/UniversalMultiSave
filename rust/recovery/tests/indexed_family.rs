//! Execute generated history and retirement code with mocked engine handles.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::{
    keys::binding_key,
    transfer::{art_order, builder_surfaces::records::indexed::address, dialogs},
};

#[test]
fn trim_rebinds_every_control_and_its_original_slot() {
    let path = "panel.win";
    let key = binding_key(path, "Dialog");
    let names = [
        "panel.grid[0]",
        "panel.grid[1]",
        "panel.tip[0]",
        "panel.grid[2]",
        "panel.tip[1]",
    ]
    .map(String::from);
    let controls = names
        .iter()
        .map(|n| {
            (
                n.clone(),
                "c_triggerControlTypeLabel".to_owned(),
                address(n).1,
            )
        })
        .collect();
    let code = art_order::family(
        &[(path.into(), key.clone(), None)],
        &[(path.into(), controls)].into(),
    )
    .unwrap()
    .join("\n");
    let retire = dialogs::retirement(
        vec![(path.into(), names.to_vec())],
        &names.iter().cloned().collect(),
        &Default::default(),
        &names.iter().map(|n| (n.clone(), address(n).1)).collect(),
        false,
    );
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        &code,
        &[
            "UMSF50_Keep",
            "UMSF49_ArtCount",
            &format!("UMSF49_ArtTrim{key}"),
        ],
    );
    galaxy_functions::append(
        &mut script,
        &retire.code.join("\n"),
        &[&format!("UMSX_Retire{key}")],
    );
    let test = include_str!("indexed_family.js")
        .replace("@key", &key)
        .replace("@grid", &binding_key("panel.grid[i0]", "Control"))
        .replace("@tip", &binding_key("panel.tip[i0]", "Control"));
    script.push_str(&test);
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
