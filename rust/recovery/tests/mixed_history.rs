//! Execute the exact journal emitted by the Rust compiler. Engine identity,
//! seats and bank storage are doubles; order, trim, pop and preflight are
//! the production Galaxy bodies. This is not a game client test.
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::{
    keys::binding_key,
    transfer::{art_order::Children, pair_history},
};

fn script(input: &str) -> String {
    // The journal only uses scalar locals and ordinary function signatures.
    let mut out = String::new();
    for line in input.lines() {
        let line = line.trim();
        if line.starts_with("//") {
            continue;
        }
        let mut js = line.to_owned();
        for ty in ["void ", "int ", "string ", "bool "] {
            if let Some(tail) = line.strip_prefix(ty) {
                if line.ends_with('{') {
                    js = format!("function {tail}");
                    for param in ["int ", "string ", "bool "] {
                        js = js.replace(param, "");
                    }
                } else {
                    js = format!("let {tail}");
                }
                break;
            }
        }
        out.push_str(&js);
        out.push('\n');
    }
    out
}

#[test]
fn same_leaf_different_roots_and_interleaved_indexed_dialogs() {
    let plans =
        pair_history::Plans::from([("seats[i0].window".into(), ("seats[i0].image".into(), 2))]);
    let family = Children::from([
        ("overlay.art".into(), vec![]),
        (
            "panel.menu".into(),
            vec![
                (
                    "left.action".into(),
                    "c_triggerControlTypeButton".into(),
                    "left".into(),
                ),
                (
                    "right.action".into(),
                    "c_triggerControlTypeButton".into(),
                    "right".into(),
                ),
            ],
        ),
    ]);
    let mut code = pair_history::render_with(plans, family).unwrap().join("\n");
    code.push('\n');
    code.push_str(include_str!(
        "../../../src/ums_scenario/galaxy/ConditionalRaw57.galaxy"
    ));
    let test = include_str!("fixtures/mixed_history.js")
        .replace("@panel", &binding_key("panel.menu", "Dialog"))
        .replace("@art", &binding_key("overlay.art", "Dialog"))
        .replace("@seat", &binding_key("seats[i0].window", "Dialog"))
        .replace("// @journal", &script(&code));
    let runtime = Runtime::new().unwrap();
    let context = Context::full(&runtime).unwrap();
    context.with(|ctx| ctx.eval::<(), _>(test).catch(&ctx).unwrap());
}
