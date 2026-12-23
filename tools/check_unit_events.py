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


def verify(script, report):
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
    for i, name in enumerate(names[:-4]):
        if name in ("UMS_AutoSave", "UMS_AutoRestore") and i and names[i-1]=="void" and names[i+1:i+4]==["(",")","{"]:
            if name in sections:
                raise ValueError(f"Duplicate {name}")
            sections[name] = "\n".join(names[i+4:ends[i+3]])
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
