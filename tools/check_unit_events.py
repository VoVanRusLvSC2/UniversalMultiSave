"""Check real registration sites and slot checks inside the packed game copy."""
from collections import Counter
import hashlib
from pathlib import Path
import re
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from map_io.archive import stage_map
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.templates import galaxy


def verify_placed(script, report):
    """Match original unit IDs and all filters to the exact emitted rebind body."""
    required = Counter()
    for row in report.splitlines():
        if row.startswith("PlacedSubscription\t"):
            _,target,uid,kind,center = row.split("\t")
            required[target,uid,"TriggerAddEvent"+kind,center=="1"] += 1
    if not required:
        return 0
    stream = list(tokens(script))
    ends = pairs(stream)
    names = [t.text for t in stream]
    start, = [i+4 for i,name in enumerate(names) if name=="UMSR_Rebind"
              and names[i-1:i+4]==["void","UMSR_Rebind","(",")","{"]]
    finish = ends[start-1]
    if sum(names[i:i+4]==["UMSR_Rebind","(",")",";"] for i in range(len(names)))!=1:
        raise ValueError("Missing or repeated placed listener restore hook")
    expected = Counter()
    actual = Counter()
    targets = {key[0] for key in required}
    original = Counter()
    site = None
    for i, name in enumerate(names[:-5]):
        if names[i:i+4]==["u","=","UMS_Placed","("] and start<=i<finish:
            site = names[i+4]
        if name in ("UMSX_TriggerAddEventUnitRangePoint", "UMSX_TriggerAddEventUnitRegion", "UMSX_TriggerAddEventPlayerPropChange", "UMSX_TriggerAddEventDialogControl"): name=name.removeprefix("UMSX_")
        if not name.startswith("TriggerAddEventUnit") or names[i+1]!="(" or names[i+2] not in targets:
            continue
        target=names[i+2]
        stop=ends[i+1]
        args=names[i+4:stop]
        variable=args[:2]==["UnitRefFromVariable","("] and args[3:5]==[")",","]
        center=name=="TriggerAddEventUnitRange" and (args[:2]==["null",","] or variable)
        if start<=i<finish:
            actual[target,site,name,center,tuple(args)]+=1
            site=None
            continue
        prefix=args[:5] if center and variable else ["null",","] if center else ["UnitRefFromUnit","("]
        k=len(prefix)
        if len(args)<k+4 or args[:k]!=prefix or args[k] not in ("UnitFromId","UMS_Placed"):
            continue
        uid=args[k+2]
        key=target,uid,name,center
        if key not in required:
            continue
        original[key]+=1
        tail=args[k+4:]
        if name=="TriggerAddEventUnitRangePoint" and tail[2:4]==["UnitGetPosition","("]:
            tail=tail[:2]+["UMSX_RangeOrigin","(",target,")"]+tail[9:]
        if name=="TriggerAddEventUnitRange" and not center and tail[2] in ("UnitFromId","UMS_Placed"):
            if names[start:finish].count("center")==0 or not any(
                names[j:j+6]==["center","=","UMS_Placed","(",tail[4],")"] for j in range(start,finish)):
                raise ValueError("Missing range center "+target)
            tail=tail[:2]+["center"]+tail[6:]
        expected[(*key,tuple(prefix+["u"]+tail))]+=1
    if original!=required or expected!=actual:
        raise ValueError("Placed listener source, restored ID or filters do not match")
    return sum(actual.values())


def verify(script, report):
    verify_placed(script, report)
    claims = {}
    expected_events = Counter()
    marker = "Native variable lookup and live unit slot checked for "
    for line in report.splitlines():
        if line.startswith("Supported\ttrigger\t") and marker in line:
            trigger = line.split("\t")[2]
            if trigger in claims:
                raise ValueError(f"Duplicate report entry {trigger}")
            for event in re.findall(r"\bTriggerAddEvent\w+",line.split("\t",3)[3].partition(marker)[0].partition(", ")[2]):
                expected_events[trigger,event] += 1
            claims[trigger] = set(line.partition(marker)[2].partition(". Event delivery")[0].split(", "))
    if not claims:
        return 0, 0
    stream = list(tokens(script))
    ends = pairs(stream)
    names = [t.text for t in stream]
    sections = {}
    registered = {name:set() for name in claims}
    actual_events = Counter()
    rebind = range(0)
    for i, name in enumerate(names[:-4]):
        if name=="UMSR_Rebind" and names[i-1]=="void" and names[i+1:i+4]==["(",")","{"]:
            rebind=range(i+4,ends[i+3])
        if i in rebind:
            continue
        if name in ("UMS_AutoSave", "UMS_AutoRestore") and i and names[i-1]=="void" and names[i+1:i+4]==["(",")","{"]:
            if name in sections:
                raise ValueError(f"Duplicate {name}")
            sections[name] = "\n".join(names[i+4:ends[i+3]])
        if name in ("UMSX_TriggerAddEventUnitRangePoint", "UMSX_TriggerAddEventUnitRegion", "UMSX_TriggerAddEventPlayerPropChange", "UMSX_TriggerAddEventDialogControl"): name=name.removeprefix("UMSX_")
        if name.startswith("TriggerAddEvent") and names[i+1]=="(" and names[i+2] in claims:
            actual_events[names[i+2],name] += 1
            for j in range(i+3, ends[i+1]-3):
                if names[j:j+2]==["UnitRefFromVariable","("] and names[j+3]==")":
                    registered[names[i+2]].add(names[j+2][1:-1])
    if claims != registered or actual_events != expected_events:
        raise ValueError("Original variable registration changed or missing")
    paths = set.union(*claims.values())
    for path in paths:
        indexes = re.findall(r"\[([0-9]+)\]", path)
        field = path
        for ordinal, index in enumerate(indexes):
            field = field.replace(f"[{index}]",f"[i{ordinal}]",1)
        key = "A"+hashlib.sha256((field+"unit").encode()).hexdigest()[:16]
        key += "".join("_"+i for i in indexes)
        for action in ("Save","Restore"):
            expected = galaxy("CheckEventUnit"+action).replace("@path",path).replace("@key",key)
            needle = "\n".join(t.text for t in tokens(expected))
            if sections["UMS_Auto"+action].count(needle)!=1:
                raise ValueError(f"Expected one {action} check for {path}")
    return len(claims), len(paths)


def game_source(root):
    script = (root/"MapScript.galaxy").read_text(encoding="utf-8-sig")
    if "UMSMapSource" not in script:
        return script
    previous = None
    for token in tokens(script):
        if previous and previous.text=="include" and token.text=='"UMSMapSource"':
            source = (root/"Base.SC2Data/UMSMapSource.galaxy").read_text(encoding="utf-8-sig")
            return script[:previous.start]+"\n"+source+"\n"+script[token.end:]
        previous = token
    return script


def inspect(archive, tsv):
    report = tsv.read_text(encoding="utf-8-sig")
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)/"components"
        stage_map(archive,root)
        return verify(game_source(root),report)


if __name__=="__main__":
    print(inspect(Path(sys.argv[1]),Path(sys.argv[2])))
