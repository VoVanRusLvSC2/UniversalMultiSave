"""Scoreboard cursor ownership and retirement in the playable copy."""
from pathlib import Path
import sys

from ums_scenario.frontend.recovery_ast import board_families
from ums_scenario.fields import generate
from ums_scenario.compiler.window_templates import close_releases
from ums_scenario.analysis.actions import route_observers
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_bindings, verify_board_releases, tokens, pairs

source = """
int gv_score;
int[3] gv_list;
void Setup() {
    int i = 1;
    BoardCreate(2,3,PlayerName(i),Color(100,100,100));
    BoardMinimizeSetState(BoardLastCreated(),PlayerGroupAll(),true);
    gv_score = BoardLastCreated();
    while (i<3) {
        BoardCreate(2,3,PlayerName(i),Color(100,100,100));
        gv_list[i] = BoardLastCreated();
        BoardItemSetText(BoardLastCreated(),1,1,PlayerName(i));
        BoardItemSetBackgroundColor(gv_list[i],1,1,Color(0,0,0));
        i+=1;
    }
}
void Dispose(int i) {
    BoardDestroy(gv_score);
    BoardDestroy(gv_list[i]);
}
"""
assert board_families(source,()) == {"gv_list[]","gv_score"}
for change in ("Read(gv_list[i]);", "Wait(1,c_timeGame);", "Other();", "gv_list[i]=gv_score;"):
    assert not board_families(source.replace("BoardItemSetText",change+"BoardItemSetText"),())
assert not board_families(source.replace("BoardDestroy(gv_list[i]", "BoardDestroy(gv_list[Next()]"),())
assert not board_families(source,{"gv_list"})
code, report = generate(source,(),(),expanded=True)
assert report.count("BoardRelease50")==2, report
stream = list(tokens(code))
verify_startup_bindings(stream,pairs(stream),report.splitlines())
game = close_releases(route_observers(source),report)
assert game == close_releases(game, report)
assert "gv_list[i]=0;" in game and "gv_score=0;" in game
assert "BoardDestroy(gv_list[i]); gv_list[i]=0;" in close_releases(source,report)
for bad in ("", "gv_list[1]=0;", "gv_list[i]=1;"):
    stream = list(tokens(game.replace("gv_list[i]=0;",bad) if bad else game))
    try:
        verify_board_releases(stream,pairs(stream),report.splitlines())
    except ValueError:
        if not bad:
            raise
    else:
        assert not bad
print("PASS indexed boards, dynamic titles, cursor ownership and release checks")

import quickjs
import re
from ums_scenario.templates import galaxy
assert code.count("!UMSF50_BoardRecord(k)") == 2
vm=quickjs.Context()
vm.eval("""
let bag={BoardSlots:2,k:45,kBoard:1,BD1_live:1,BD1_birth:10};
const UMS_LoadInt=k=>bag[k]||0, IntToString=String;
""" + re.sub(r"(?m)^    (int|string) ","    let ",galaxy("BoardRecord50").replace(
    "bool UMSF50_BoardRecord(string key)", "function valid(key)")))
assert vm.eval('valid("k")')
for key, value in (("BoardSlots",130),("k",0),("kBoard",0),("kBoard",2),
                   ("BD1_live",0),("BD1_live",2050),("BD1_birth",0)):
    assert vm.eval(f'(() => {{let old=bag.{key};bag.{key}={value};let ok=valid("k");bag.{key}=old;return !ok;}})()')
assert vm.eval('bag.k=bag.kBoard=0;valid("k")')
print("PASS invalid board links fail preflight while vacant cells remain valid")
