"""Check Recovery offsets, fallback fragments, transitive waits and callback handles."""
import effects_reference
from ums_scenario.analysis import call_graph as graph


def inspect(text, graph=graph):
    functions = list(graph.functions(text))
    return (functions, graph.suspending(functions), list(graph.wait_calls(text)),
            list(graph.custom_entries(text, {f.name for f in functions})))


source = """
trigger pending;
void Head() { Tail(); }
void Tail() { Head(); Dependency(); }
void Start() {
    pending = TriggerCreate("Tail");
    TriggerExecute(pending, true, ((false)));
}
void Waiter() { TriggerExecute(pending, false, shouldWait); }
"""

guard = graph.DEPENDENCY_WAITS.set(frozenset({"Dependency"}))
try:
    for text in (
        source,
        'void Conditional(){if (true) {Wait(2, 1);}}',
        'void Extended(){do {Wait(1,1);} while (false);}',
        'void Empty(){}',
        'void A(){ TransmissionSendForPlayerSelect(a,b,c,d,e,f,g,h,i,j,false,k,true); }',
        'void A(){ TransmissionSendForPlayer(a,b,c,d,e,f,g,h,i,j,flag,k); }',
        'void A(){ TriggerExecute(test(1, 2), true, ((false))); }',
        'void A(){ TriggerExecute(test(1, 2), true, false || flag); }',
        'void A(){ if (true) { WaitForExternalThing(); } }',
    ):
        result = inspect(text)
        assert result == inspect(text, effects_reference), text
    _, suspended, waits, handles = inspect(source)
    assert suspended == {"Head", "Tail", "Waiter"}
    assert waits == [("Dependency", 4), ("TriggerExecute", 9)]
    assert handles == [("pending", "Tail", 6)]
finally:
    graph.DEPENDENCY_WAITS.reset(guard)
assert inspect(source)[1] == {"Waiter"}
print("PASS nested calls, dependency scope, cycles and dynamic trigger handles")

# Scalar positions must still match when a helper call follows a surrogate pair.
from ums_scenario.analysis.residual import helper_waits

code = "// \U0001f310\nvoid gf_Work(){Wait(1,c_timeGame);} void Run(){gf_Work();}"
at = code.rindex("gf_Work()")
edits = [(at, at + len("gf_Work()"), "Resume();")]
assert not list(helper_waits(code, edits, {"gf_Work"}))
for include in ("void Other(){gf_Work();}", "void Broken(){"):
    rows = list(helper_waits(code, edits, {"gf_Work"}, [include]))
    assert [row[:3] for row in rows] == [("NativeWait", 1, "gf_Work")], rows
assert list(helper_waits(code, [(at, at + 1, "")], {"gf_Work"}))[0][0] == "NativeWait"
print("PASS native residual call ranges, foreign entry paths and incomplete include syntax")
