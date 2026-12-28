"""Check Recovery offsets, fallback fragments, transitive waits and callback handles."""
from unittest.mock import patch
from ums_scenario.analysis import call_graph as graph


def inspect(text):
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
        with patch.object(graph, "core", None):
            assert result == inspect(text), text
    _, suspended, waits, handles = inspect(source)
    assert suspended == {"Head", "Tail", "Waiter"}
    assert waits == [("Dependency", 4), ("TriggerExecute", 9)]
    assert handles == [("pending", "Tail", 6)]
finally:
    graph.DEPENDENCY_WAITS.reset(guard)
assert inspect(source)[1] == {"Waiter"}
print("PASS nested calls, dependency scope, cycles and dynamic trigger handles")
