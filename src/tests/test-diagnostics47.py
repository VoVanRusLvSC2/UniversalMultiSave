from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from script_diagnostics import compare

with tempfile.TemporaryDirectory() as folder:
    a,b=[Path(folder)/f"{name}.txt" for name in ("before","after")]
    event="Event response function 'EventUnit' has no matching event\n"
    message="Trigger Error in 'Run': Bad parameter (value: 32#4)\n"
    body=event+message+"   Near line 27 in Run() in MapScript.galaxy\n"
    a.write_text(body,encoding="utf-8-sig")
    b.write_text("StarCraft II\n<ComputerUser> private\nExecutable private\n"+
                 body.replace("32#4","11#8").replace("27","99")+event+"Cannot find function\n",
                 encoding="utf-8")
    report=compare([a],[b])
    assert report["baselineCount"]==2 and report["candidateCount"]==4,report
    assert report["additionalOccurrences"]==2
    assert "private" not in repr(report)
    assert [r["change"] for r in report["diagnostics"]]==["new","increased","same"]
    assert report["diagnostics"][-1]["candidateSites"]==[("Run",99,"MapScript.galaxy")]
    assert compare([],[])["additionalOccurrences"]==0
print("PASS script log comparison includes event warnings, new messages and repeated diagnostics")
