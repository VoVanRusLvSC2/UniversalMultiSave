"""Only complete recursive families may contribute control bindings."""
from ums_scenario.compiler.recursive import RecursiveEntries
from ums_scenario.compiler.worker import wait_worker
from ums_scenario.waits import helper_graph


def rejected_children_leave_no_bindings():
    """A later rejection cannot publish another child's tentative owner."""
    from functools import partial

    source = """
void Bad(){timer t; t=TimerCreate(); Wait(1,c_timeGame); TimerPause(t,true);}
void Good(){Wait(1,c_timeGame); Apply(7);}
"""
    graph = helper_graph(source)
    slots, bindings = {}, {}
    compile_child = partial(wait_worker, staging={}, staged_bindings=bindings, inferred_slots=slots)
    family = RecursiveEntries(2, source, False, compile_child)
    prefix = "// Actions\nif (!runActions) {return true;}\n"
    try:
        # The pending stack compiles Good first. Bad's live timer cannot be moved.
        family._expand(prefix + "Bad(); Good(); return true;", graph, True)
    except ValueError as exc:
        assert "live timer local" in str(exc)
    else:
        raise AssertionError("an unbound live timer was accepted")
    assert not slots and not bindings and not family.entries
    family._expand(prefix + "Good(); return true;", graph, True)
    owner = family.entries["Good"][0]
    assert set(slots) == set(bindings) == {owner}


rejected_children_leave_no_bindings()
print("PASS rejected helper families leave no tentative control or staging slots")
