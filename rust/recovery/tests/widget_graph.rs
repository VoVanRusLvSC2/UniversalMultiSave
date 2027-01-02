//! Exercise actual Galaxy functions with a deterministic two-namespace allocator.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};
#[test]
fn dynamic_graph_keeps_aliases_draw_order_slots_and_owner_generations() {
    let source = include_str!("../../../src/ums_scenario/galaxy/WidgetGraph.galaxy");
    let names = source
        .lines()
        .filter(|l| !l.starts_with(' ') && l.ends_with('{'))
        .map(|l| {
            l.split_once('(')
                .unwrap()
                .0
                .split_whitespace()
                .last()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let mut script = String::new();
    galaxy_functions::append(&mut script, source, &names);
    script.push_str(include_str!("widget_graph.js"));
    let engine = Runtime::new().unwrap();
    let ctx = Context::full(&engine).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
