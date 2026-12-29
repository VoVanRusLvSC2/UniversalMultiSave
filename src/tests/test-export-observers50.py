"""Use the same compiled audit in GUI snippets and the game script."""
from ums_scenario.frontend.recovery_ast import _analysis
from ums_scenario.native import core

header = """// trigger gt_fake;
void libA55E0401_InitLib () {
    // Global Structures
    DialogControlSetVisible(a,p,false);
}
// 🗺
"""
body = """// Global Structures
void Activate(){
    DialogControlSetVisible(Once(),p,false);
    DialogControlSetEnabled(b,p,false);
    DialogControlSetVisible(c,p,true);
}"""
adapter = "void Prepare(){DialogControlSetEnabled(First(),p,true);}"
ast = _analysis()
for flag in (None, False, True):
    movie = "" if flag is None else core.film_module(flag)
    game, installed, snippets, counts = core.observe_export(
        ast, header + body, movie + adapter, flag, [body, "", body]
    )
    assert game == header + snippets[0]
    assert snippets == [snippets[0], "", snippets[0]]
    assert snippets[0].count("UMSX_DialogControlSetVisible(") == 2
    assert snippets[0].count("Once()") == 1
    assert installed == movie + adapter.replace("DialogControl", "UMSX_DialogControl")
    assert counts == ("ObservedCall\t1\tDialogControlSetEnabled\n"
                      "ObservedCall\t2\tDialogControlSetVisible\n")
print("PASS observer counts exclude library helpers, preserve cinema and GUI snippets")
