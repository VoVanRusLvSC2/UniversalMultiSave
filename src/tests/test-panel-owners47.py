"""Comments cannot authorize a worker to run before its panel exists."""
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from check_panel_owners import verify_panels
from ums_scenario.frontend.recovery_ast import panel_stamps
from ums_scenario.compiler.frames import frame_io

key = '"UMS47.Sequence."+IntToString(gv_panel)'
writer = 'bool UMSW_Run2(){ DataTableSetInt(true,'+key+',uwEpoch); return true; }'
reader = 'bool UMSW_Run1(){ DataTableGetInt(true,'+key+'); return true; }'
fake = 'bool UMSW_Run3(){ // Restore literal panel owner DataTableSetInt(true,'+key+',uwEpoch);\n return true; }'
assert panel_stamps(fake) == [[], []]
assert panel_stamps(writer.replace("uwEpoch", "0")) == [[], []]
assert panel_stamps(writer) == [["gv_panel"], []]
workers = {1:reader, 2:writer, 3:fake}
code = frame_io({i:(f"gt_Test{i}",body,1,{}) for i,body in workers.items()}, [])
launch = code.split("bool UMSW_Launch(",1)[1].split("\n}",1)[0]
verify_panels(workers, [launch])
for group, runs in [
    ({1:reader,3:fake},[launch]),
    (workers,[launch,launch]),
    (workers,[launch.replace("uwOwner[i]==2","uwOwner[i]==3")]),
    (workers,[launch.replace("i=1;", "i=2;")]),
]:
    try:
        verify_panels(group, runs)
    except ValueError:
        continue
    raise AssertionError("Invalid panel schedule accepted")
print("PASS panel ownership from AST, missing producer and wrong launch order rejected")
