//! Exercise the actual Galaxy predicate with remapped and inactive seats.
//! Only the declarations of this fixed template need translation for QuickJS.
use rquickjs::{Context, Runtime};

#[test]
fn a_future_override_for_any_active_recipient_requires_a_fresh_window() {
    let source = include_str!("../../../src/ums_scenario/galaxy/WindowReuse55.galaxy")
        .replace(
            "bool UMSW55_Reusable(string key,int id)",
            "function UMSW55_Reusable(key,id)",
        )
        .replace("    int ", "    let ")
        .replace("    string ", "    let ");
    let vm = Runtime::new().unwrap();
    let ctx = Context::full(&vm).unwrap();
    ctx.with(|ctx| {
        ctx.eval::<(), _>(source).unwrap();
        let checks = ctx.eval::<i32, _>(include_str!("window_reuse.js")).unwrap();
        assert_eq!(checks, 100 * 16 * 3);
    });
}
