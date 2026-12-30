"""Library startup proofs must survive a fresh session and alias reset."""

import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from ums_scenario.analysis.external_state import external_state
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, permanent_triggers


SCRIPT = """include "LibA"
trigger gt_Run;
bool gt_Run_Func(bool testConds,bool runActions){return true;}
void InitMap(){InitLibrary();gt_Run=TriggerCreate("gt_Run_Func");}
void Pick(){libA_gv_callback=gt_Run;TriggerEnable(libA_gt_Ready,true);}
"""
HEADER = "trigger libA_gt_Ready;\ntrigger libA_gv_callback;\n"
BODY = """include "LibA_h"
include "scripts/helper"
bool didInit=false;
bool Ready(bool testConds,bool runActions){return true;}
void Register(){
    libA_gt_Ready=TriggerCreate("Ready");
    TriggerAddEventDialogControl(libA_gt_Ready,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
void InitLibrary(){
    if(didInit){return;}
    didInit=true;
    Register();
}
"""
HELPER = "void Fire(){TriggerExecute(libA_gv_callback,true,false);}"
EVENTS = ["TriggerAddEventDialogControl"]
EXPECTED = {"libA_gt_Ready": ["Ready", EVENTS], "gt_Run": ["gt_Run_Func", []]}


def analyze(root, source=SCRIPT):
    state = ScriptState()
    items = external_state(root, source, [root], state.warnings, refs=state.static_refs,
                           startup=state.external_triggers, waits=state.library_waits)
    state.rows = [(name, kind, []) for kind, name, *_ in items]
    state.roots.update(name for name, *_ in state.rows)
    return state


def write(folder, name, text):
    dst = folder / name
    dst.parent.mkdir(exist_ok=True, parents=True)
    dst.write_text(text, encoding="utf-8")
    return dst


def document(mod):
    return f"<Doc><Dependencies><Value>file:Mods/{mod}.SC2Mod</Value></Dependencies></Doc>"


with TemporaryDirectory() as tmp:
    root = Path(tmp)
    lib = root / "Mods/A.SC2Mod"
    nested = root / "Mods/B.SC2Mod"
    write(root, "DocumentInfo", document("A"))
    write(lib, "DocumentInfo", document("B"))
    write(nested, "DocumentInfo", document("A"))
    write(lib, "Base.SC2Data/LibA_h.galaxy", HEADER)
    body = write(lib, "Base.SC2Data/LibA.galaxy", BODY)
    helper = write(nested, "scripts/helper.galaxy", HELPER)
    state = analyze(root)
    assert state.external_triggers == EXPECTED, (state.external_triggers, state.warnings)
    assert state.static_refs == {"libA_gv_callback": ("gt_Run",)}
    if sys.platform == "win32":
        # Reuse the same graph with both providers packed and mpyq unavailable.
        from unittest.mock import patch
        from ums_scenario.pack import ADAPTER, map_core
        packed = root / "Packed"
        write(packed, "DocumentInfo", document("A"))
        for provider in (lib, nested):
            work = packed / provider.name
            work.mkdir()
            archive = map_core().pack_components(provider, work, ADAPTER, [])
            destination = packed / "Mods" / provider.name
            destination.parent.mkdir(exist_ok=True)
            Path(archive.path).rename(destination)
        with patch.dict(sys.modules, {"mpyq": None}):
            archive_state = analyze(packed)
        assert archive_state.external_triggers == EXPECTED, archive_state.warnings
        assert archive_state.static_refs == state.static_refs
        assert archive_state.warnings == state.warnings
        assert archive_state.rows == state.rows
        print("PASS packed and folder dependencies produce identical external trigger and field plans")
    code, report = generate(SCRIPT, [], [], expanded=True, scripts=state)
    assert not index(code)["errors"]
    for key, (cb, _) in EXPECTED.items():
        assert code.count(f'TriggerGetFunction({key})!="{cb}"') == 3, code
        assert code.count(f"UMS_RegisterTrigger(k,{key})") == 1
        assert "Supported\ttrigger\t" + key + "\t" in report
    assert "Supported\ttrigger\tlibA_gv_callback\t" in report
    assert "libA_gv_callback=gt_Run;" in code and "libA_gv_callback=null;" in code
    assert "Invalid trigger alias libA_gv_callback" in code
    assert "TriggerAddEventDialogControl(" not in code and "InitLibrary();" not in code
    print("PASS guarded library callback, transitive mod dependency, cyclic document graph and nullable alias")

    closure = HEADER + BODY + HELPER + SCRIPT
    assert permanent_triggers(closure, library_startup=True) == EXPECTED
    for before, after in (
        ("didInit=false", "didInit=true"),
        ("didInit=true;", ""),
        ("didInit=true;", "didInit=false;"),
        ("didInit=true;", "didInit=true;didInit=false;"),
        ("if(didInit)", "if(GameIsTestMap(false))"),
        ("Register();", "if(true){Register();}"),
        ("Register();", "Register();Register();"),
        ("Register();", "return;Register();"),
        ("InitLibrary();", "InitLibrary();InitLibrary();"),
        ("InitLibrary();", "if(true){InitLibrary();}"),
        ("c_playerAny", "EventPlayer()"),
        ("return true;", "TriggerDestroy(TriggerGetCurrent());return true;"),
    ):
        changed = closure.replace(before, after)
        assert before in closure
        assert "libA_gt_Ready" not in permanent_triggers(changed, library_startup=True), changed
    print("PASS implicit startup, conditional execution, counterexamples to guard ownership and event stability")

    for action in ("TriggerDestroy(libA_gt_Ready);", "Other(libA_gt_Ready);",
                   "TriggerAddEventMapInit(libA_gt_Ready);", 'TriggerDestroy(TriggerFind("Ready"));',
                   "TriggerGetExecCount(libA_gt_Ready);"):
        helper.write_text(HELPER + "void Break(){"+action+"}")
        assert "libA_gt_Ready" not in analyze(root).external_triggers, action
    helper.write_text(HELPER + "void Bad(){TriggerDestroy(libA_gv_callback);}")
    assert "gt_Run" not in analyze(root).external_triggers
    helper.write_text(HELPER)
    helper.write_text(HELPER + "\nvoid Nested(){Wait(0.25,c_timeGame);}")
    body.write_text(BODY.replace("return true;", "Nested();return true;"))
    suspended = analyze(root)
    assert "scripts/helper.galaxy:2 Nested -> Wait" in suspended.library_waits["libA_gt_Ready"]
    _, report = generate(SCRIPT, [], [], expanded=True, scripts=suspended)
    assert "Partial\ttrigger\tlibA_gt_Ready\t" in report
    assert "Supported\ttrigger\tlibA_gt_Ready\t" not in report
    print("PASS library call graph keeps nested suspensions separate from proven trigger lifetime")
    body.write_text(BODY)
    header = lib / "Base.SC2Data/LibA_h.galaxy"
    header.write_text(HEADER + "\nint unfinished[;")
    rejected = analyze(root)
    assert not rejected.external_triggers and not rejected.library_waits
    header.write_text(HEADER)
    assert analyze(root).external_triggers == EXPECTED
    print("PASS malformed header cannot publish partial callbacks and a corrected header rebinds")
    write(lib, "scripts/helper.galaxy", "void Conflict(){}")
    assert not analyze(root).external_triggers
    for bad in ("scripts/missing", "../outside", "TriggerLibs/Custom"):
        body.write_text(BODY.replace("scripts/helper", bad))
        assert not analyze(root).external_triggers
    print("PASS cross-file destruction, native counters, ambiguous, missing and out-of-root includes fail closed")

MODE = """trigger gt_Only;
bool Only(bool c,bool a){return true;}
void Choose(trigger t){if(GameIsTestMap(false)){}else{TriggerDestroy(t);}}
void Register(){
    gt_Only=TriggerCreate("Only");
    TriggerAddEventMouseClicked(gt_Only,c_playerAny,c_mouseButtonMiddle,true);
    Choose(gt_Only);
}
void InitMap(){Register();}
"""


def modes(source):
    conditions = {}
    discovered = permanent_triggers(source, library_startup=True, session_modes=conditions)
    return discovered, conditions


discovered, predicates = modes(MODE)
assert discovered == {"gt_Only": ["Only", ["TriggerAddEventMouseClicked"]]}
assert predicates == {"gt_Only": "GameIsTestMap(false)"}
assert modes(MODE.replace("{}else{TriggerDestroy(t);}", "{TriggerDestroy(t);}else{}"))[1] == {
    "gt_Only": "!GameIsTestMap(false)"}
assert not permanent_triggers(MODE)
for changed in (
    MODE.replace("GameIsTestMap(false)", "Other(false)"),
    MODE.replace("false", "Other()"),
    MODE.replace("Choose(gt_Only);", "if(true){Choose(gt_Only);}"),
    MODE.replace("Choose(gt_Only);", "Choose(gt_Only);Choose(gt_Only);"),
    MODE.replace("TriggerDestroy(t);", "Other(t);TriggerDestroy(t);"),
    MODE.replace("TriggerDestroy(t);", "TriggerDestroy(t);Other();"),
    MODE + "void Expose(){TriggerExecute(gt_Only,true,false);}",
    MODE + "void Destroy(){TriggerDestroy(gt_Only);}",
    MODE + "bool GameIsTestMap(bool a){return true;}",
    MODE + "void TriggerDestroy(trigger t){}",
):
    assert not modes(changed)[0], changed

state = ScriptState(external_triggers=discovered, session_modes=predicates)
optional, audit = generate(MODE, [], [], expanded=True, scripts=state)
assert "Supported\ttrigger\tgt_Only\t" in audit
assert "Different trigger environment" in optional
guard = optional.split("bool UMS_AutoCheckFields(", 1)[1].split("\n}", 1)[0]
assert "mask=UMS_LoadInt(k);" not in guard or "int mask;" in guard, guard
assert "if (GameIsTestMap(false)) { if (gt_Only!=null) { UMS_RegisterTrigger" in optional
assert "GameIsTestMap(false) && (gt_Only==null" in optional
assert "UMS_SaveInt(k,1);" in optional and "UMS_SaveInt(k,2);" in optional
assert not index(optional)["errors"]
from ums_scenario.rewind import rewind_handlers
from ums_scenario.templates import Lifecycle
rewound, _ = rewind_handlers(MODE, optional, Lifecycle(), session_modes=predicates)
assert "if (GameIsTestMap(false) && gt_Only!=null && TriggerActiveCount(gt_Only)>0)" in rewound
print("PASS session-dependent disposal protects refresh, save, preflight, stop and restore on both branches")

import quickjs

def execute(generated, title, *, optional_key, alias, owner, names):
    # Execute just the emitted checkpoint sections, never the map's own code.
    vm = quickjs.Context()
    vm.eval("""
        let test, k, mask, dead, fault, live, changes, stops;
        let bank={}, records={};
        function UMS_SaveString(k,v){bank[k]=v;}
        function UMS_LoadString(k){return bank[k];}
        function GameIsTestMap(){return test;}
        function TriggerGetFunction(t){
            if(t===dead) throw Error("Touched a destroyed handler");
            return t.name;
        }
        function UMS_RegisterTrigger(k,t){TriggerGetFunction(t);records[k]=t;}
        function UMS_SaveInt(k,v){bank[k]=v;}
        function UMS_LoadInt(k){return bank[k]||0;}
        function DataTableSetString(g,k,v){fault=v;}
        function TriggerActiveCount(t){TriggerGetFunction(t);return 1;}
        function TriggerStop(t){TriggerGetFunction(t);stops++;}
        function UMSX_TriggerStop(t){TriggerStop(t);}
        function check(x){if(!x)throw Error("bad state "+fault);}
    """)
    vm.eval(generated)
    def create():
        for name, callback in names.items():
            present = "{name:"+repr(callback)+"}"
            if name == optional_key:
                present = f"test ? {present} : dead"
            vm.eval(f"{name}={present};")
    for mode in ("true", "false"):
        vm.eval(f"test={mode};dead={{}};records={{}};bank={{}};fault=null;")
        create()
        count = len(names) - int(mode == "false")
        for i in range(100):
            target = owner if i % 2 == 0 else "null"
            opposite = "null" if i % 2 == 0 else owner
            vm.eval(f"{alias}={target};refresh();save();check(!fault);check(Object.keys(records).length==={count});")
            if i % 5 == 0:
                vm.eval("records={};")
                create()
                vm.eval("refresh();")
            vm.eval(f"""{alias}={opposite};
                check(validate());check(!fault);
                // Only map callbacks can be stopped. An external callback has no replacement worker.
                stops=0;stop();check(stops==={count - 1});
                restore();check(!fault);check({alias}==={target});
                check(Object.keys(records).length==={count});
                {alias}={opposite};
                check({alias}==={opposite});
            """)
        vm.eval("test=!test;")
        create()
        vm.eval("check(!validate()); check(!!fault); fault=null; test=!test;")
        create()
        vm.eval(f"""
            {owner}.name="other"; check(!validate()); check(!!fault);
        """)
    print("PASS", title, len(names), "handlers, 100 live and 100 retired cycles, fresh handles, changed environment and callback")

def function(script, old, name):
    block=script.split(old+"(",1)[1].split("{",1)[1]
    depth=1
    for i,c in enumerate(block):
        depth+=(c=="{")-(c=="}")
        if depth==0:
            return ("function "+name+"(){"+block[:i+1]).replace("string k;","").replace("int mask;","").replace("int p;","").replace("runActions","true")
    raise AssertionError(name)
def sections(script):
    return "\n".join(function(script,old,name) for old,name in [
        ("void UMS_AutoRefresh","refresh"),("void UMS_AutoSave","save"),
        ("void UMS_AutoRestore","restore"),("void UMSR_Stop","stop"),
        ("bool UMS_AutoCheckFields","validate")])

joint = MODE.replace("void InitMap(){Register();}", "").replace("Register()", "RegisterMode()")
joint += SCRIPT.replace("InitLibrary();", "InitLibrary();RegisterMode();")
joint_state = ScriptState(roots={"libA_gt_Ready","libA_gv_callback"},
    rows=[("libA_gt_Ready","trigger",[]),("libA_gv_callback","trigger",[])],
    static_refs={"libA_gv_callback":("gt_Run",)},
    external_triggers={**EXPECTED,**discovered},session_modes=predicates)
joint_code, _ = generate(joint, [], [], expanded=True, scripts=joint_state)
joint_adapter, _ = rewind_handlers(joint, joint_code, Lifecycle(), session_modes=predicates)
execute(sections(joint_adapter), "library fixture", optional_key="gt_Only", alias="libA_gv_callback",
        owner="gt_Run", names={key:value[0] for key,value in joint_state.external_triggers.items()})

# A higher-priority provider fails after parsing. None of its graph entries
# may shadow a valid fallback or turn its callback into an ambiguous one.
from unittest.mock import patch
from ums_scenario.native import core
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    write(root, "DocumentInfo", "<Doc><Dependencies><Value>file:Mods/A.SC2Mod</Value>"
          "<Value>file:Mods/B.SC2Mod</Value></Dependencies></Doc>")
    for name in ("A", "B"):
        mod = root / f"Mods/{name}.SC2Mod"
        write(mod, "Base.SC2Data/LibA_h.galaxy", HEADER)
        write(mod, "Base.SC2Data/LibA.galaxy", BODY + f"\nvoid Provider{name}(){{}}")

    analyze = core.library_plan

    def observe(analysis, folder, sources, features, facts):
        result = analyze(analysis, folder, sources, features, facts)
        # Simulate failure after a complete native analysis, before publication.
        if "ProviderB" in sources[0]:
            raise OSError("incomplete provider")
        return result

    state = ScriptState()
    with patch.object(core, "library_plan", observe):
        external_state(root, SCRIPT, [root], state.warnings, library_graph=state.library_graph)
    assert any("ExternalSkipped\tlibrary\tLibA\tOSError" in w for w in state.warnings)
    assert "ProviderB" not in state.library_graph and "ProviderA" in state.library_graph
    assert state.library_graph["Ready"] is not None
print("PASS only a fully analyzed provider contributes library graph edges")
