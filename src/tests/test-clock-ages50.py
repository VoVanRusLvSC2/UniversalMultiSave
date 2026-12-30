"""Preserve library elapsed differences when a new session has another epoch."""
import quickjs

from ums_scenario.frontend.recovery_ast import clock_age_arrays, imported_clocks, verify_worker
from ums_scenario.templates import galaxy
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

library = """
timer libA_gv_watch;
fixed[3] libA_gv_stamp;
void LoadLib(){libA_gv_watch=TimerCreate();}
void Start(){TimerStart(libA_gv_watch,60.0,false,c_timeReal);}
void Touch(int i){libA_gv_stamp[i]=TimerGetElapsed(libA_gv_watch);}
fixed Age(int i){return TimerGetElapsed(libA_gv_watch)-libA_gv_stamp[i];}
"""
script = "void InitMap(){LoadLib();} void Tick(){TimerGetElapsed(libA_gv_watch);}"


def ages(lib=library, source=script):
    calls = imported_clocks(lib, source, {"libA_gv_watch"})
    return clock_age_arrays(lib, source, calls)


assert ages() == [["libA_gv_stamp", "libA_gv_watch", 1, 1]]
for extra in ("Show(libA_gv_stamp[0]);", "libA_gv_stamp[0]=0.0;", "Other(libA_gv_stamp);",
              "TimerRestart(libA_gv_watch);", "fixed libA_gv_stamp;"):
    assert not ages(library+"void Escape(){"+extra+"}")
    assert not ages(source=script+"void Escape(){"+extra+"}")
assert not ages(library.replace("60.0,false","60.0,true"))
assert not ages(library.replace("60.0,false","Unknown(),false"))
assert not ages(library.replace("watch)-libA", "watch)+libA"))

state = ScriptState()
state.rows = [("libA_gv_watch","timer",[]), ("libA_gv_stamp[i0]","fixed",[("i0","3")])]
state.roots.update(["libA_gv_watch", "libA_gv_stamp"])
state.clock_ages["libA_gv_stamp[i0]"]="libA_gv_watch"
code, report = generate(script, {}, {}, expanded=True, scripts=state)
assert "UMSF50_SaveAge(k,libA_gv_watch,libA_gv_stamp[i0])" in code
assert "libA_gv_stamp[i0]=UMSF50_LoadAge(k,libA_gv_watch);" in code
assert "UMSF50_CheckAge(k,libA_gv_watch)" in code

helper = galaxy("ClockAge50")
verify_worker(helper)
vm = quickjs.Context()
vm.eval("""
let values={}, failure="";
const DataTableSetString=(_,key,msg)=>failure=key;
const UMS_SaveReal=(k,v)=>values[k]=v;
const UMS_LoadReal=k=>values[k];
const libA55E0401_gf_GuiGet=k=>String(values[k.slice(1)]??"");
const UMSX_ProviderElapsed=t=>t.now;
const UMSX_TimerGetElapsed=t=>t.now+t.offset;
""" + helper.replace("bool UMSF", "function UMSF").replace("fixed UMSF", "function UMSF")
    .replace("string k,timer clock", "k,clock").replace(",fixed stamp", ",stamp")
    .replace("    fixed ", "    let "))
vm.eval("""
function must(ok){if(!ok)throw Error(failure||"bad clock");}
for(let n=0;n<100;n++){
  let t={now:32.75,offset:12.0};
  must(UMSF50_SaveAge("a",t,4.5));
  must(UMSF50_SaveAge("b",t,0));
  t.now=n%2===0 ? 1 : 51;
  must(UMSF50_CheckAge("a",t));
  let a=UMSF50_LoadAge("a",t);
  let b=UMSF50_LoadAge("b",t);
  must(t.now-a===28.25 && t.now-b===32.75);
  t.now+=0.5;
  must(UMSF50_SaveAge("a",t,a) && values.a===28.75);
  a=t.now;
  must(UMSF50_SaveAge("a",t,a) && values.a===0);
}
must(!failure);
must(!UMSF50_CheckAge("missing",{now:1}));
must(!UMSF50_CheckAge("a",null));
must(!UMSF50_SaveAge("a",{now:10},11));
must(failure==="UMS.Block");
""")
print("PASS external timestamp ownership, relative age x100, fresh epochs and repeated input")

from ums_scenario.verification.clock_ages import verify_clock_ages
from ums_scenario.parser.lexer import tokens, pairs


def check_packed(text, evidence):
    stream = list(tokens(text))
    verify_clock_ages(stream, pairs(stream), evidence.splitlines())


from ums_scenario.presentation import observed_calls

code = observed_calls(code)
check_packed(code, report)
for damaged in (code.replace("UMSX_ProviderElapsed(clock)", "UMSX_TimerGetElapsed(clock)", 1),
                code.replace("UMSF50_SaveAge(k,libA_gv_watch", "UMSF50_SaveAge(k,other"),
                code.replace("UMSF50_LoadAge(k,libA_gv_watch", "UMSF50_LoadAge(k,other"),
                code.replace("UMSF50_CheckAge(k,libA_gv_watch", "UMSF50_CheckAge(k,other"),
                code.replace("while (i0<3)", "while (i0<2)"),
                code.replace("fixed stamp=now-age;", "fixed stamp=age;")):
    try:
        check_packed(damaged, report)
    except ValueError:
        continue
    raise AssertionError("Corrupt relative timestamp binding accepted")
print("PASS packed age keys, array widths, readback and native clock identity")
