//! Exercise the real history, ownership and raw presence helpers together.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::{
    keys::binding_key,
    transfer::{art_order, dialogs},
};

#[test]
fn previous_form_rebinds_controls_and_absence_retires_them() {
    let path = "form";
    let key = binding_key(path, "Dialog");
    let names = ["toggle", "button"].map(String::from);
    let controls = names
        .iter()
        .zip(["CheckBox", "Button"])
        .map(|(name, ty)| {
            (
                name.clone(),
                format!("c_triggerControlType{ty}"),
                binding_key(name, "Control"),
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
        &Default::default(),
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
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/ConditionalChild50.galaxy"),
        &["UMSF50_ConditionalPair"],
    );
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/ConditionalRaw57.galaxy"),
        &["UMSF57_ConditionalRaw"],
    );
    script.push_str(
        &include_str!("stock_form.js")
            .replace("@key", &key)
            .replace("@toggle", &binding_key("toggle", "Control"))
            .replace("@button", &binding_key("button", "Control")),
    );
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
