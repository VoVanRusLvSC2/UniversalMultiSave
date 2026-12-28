"""Verify the exact row protocol for both standalone and embedded declarations."""
from pathlib import Path
import sys

import declarations_reference as legacy
from ums_scenario.analysis.globals import declarations, extent


def compare(source):
    rows = list(declarations(source))
    old = list(legacy.declarations(source))
    assert len(rows) == len(old), (len(rows), len(old))
    for new, before in zip(rows, old):
        assert new == before, (new[:2], before[:2])
    return len(rows)


def run():
    assert compare("""
        include "Utilities"
        // Шаблон
        struct T { int a; string name; };
        const int M = 3 + N;
        T[M][2] items = make(1, g(2, 3)), spare;
        funcref<F> target;
        void f() { int hidden; }
        native int NativeFunction(int a);
    """) == 5
    for expr in ([], ["-"], ["N","-","N"], ["N","+","٢"], ["N","-"], ["3", "*", "2"],
                 ["N","+","MAX"], ["0"], ["10"], ["٠٧"], ["0000000001"], ["unknown"]):
        constants = {"N": 4, "MAX": 2147483647}
        assert extent(expr, constants) == legacy.extent(expr, constants)
    from ums_scenario.analysis.globals import ScriptState
    state = ScriptState(aliases={"Group": ("Node", ["libN + 1"]), "Listener": ("trigger", [])})
    state.add_storage(list(declarations("""
        const int libN = 2;
        struct Node { Listener event; fixed[libN] weights; };
        Group[2] batches;
        Listener listener;
    """)))
    assert state.roots == {"batches", "listener"}
    assert state.handles == {"listener"} and state.external_sizes == {"libN": 2}
    assert state.rows[1] == ("batches[i0][i1].weights[i2]", "fixed",
                             [("i0", "2"), ("i1", "3"), ("i2", "2")])
    state = ScriptState(aliases={"Alias": ("Node", [])})
    state.add_storage(list(declarations("struct Node { Alias next; }; Alias item;")))
    assert state.rows == [("item.next", "Node", [])]
    from ums_scenario.native import core
    script = 'x.items[lookup(y[1])].owner = UMSL47_DialogControlLastCreated();'
    hints, _, _ = core.handle_hints([script, 'DialogDestroy(x.items[0].owner);'], {"x"})
    assert hints == {"x.items[].owner": "Ambiguous"}
    state = ScriptState()
    state.add_storage(list(declarations("""
        const int base = 0x10;
        const int stride = (base >> 2) * 3;
        int[stride + 1] items;
        int[base / 0] unknown;
    """)))
    assert state.rows == [("items[i0]", "int", [("i0", "13")]), ("unknown", "DynamicArray", [])]
    if len(sys.argv)>1:
        print(sum(compare(Path(p).read_text("utf-8-sig")) for p in sys.argv[1:]),"matching declarations")
    print("PASS globals, records, initializers, checked dimensions and references")


if __name__ == "__main__":
    run()
