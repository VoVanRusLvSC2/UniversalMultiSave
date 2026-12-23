"""Compare SC2 script diagnostics without copying log headers or machine details."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re

LOCATION = re.compile(r"Near line (\d+) in (.*?)\(\) in (.+?\.galaxy)\s*$",re.I)
HEADER = re.compile(r"^(?:<[^>]+>|[-=]{3,}|StarCraft II\b|Executable\b|Version\b|Time\b|Settings\b)",re.I)
MESSAGE = re.compile(r"^(?:Trigger Error|Event response|Cannot |Could not |Error |Script |Invalid |Unrecognized |Unknown |Expected |Syntax |Warning|Failed |Too many |Missing |Unexpected |Unable |Function |Variable |Native |Array |No such |Division |Stack |Parameter )",re.I)


def collect(paths):
    counts=Counter()
    sites=defaultdict(set)
    for path in paths:
        current=None
        for line in Path(path).read_text("utf-8-sig",errors="replace").splitlines():
            line=line.strip()
            if not line or HEADER.match(line):
                current=None
                continue
            match=LOCATION.fullmatch(line)
            if match:
                if current is not None:
                    number,fn,script=match.groups()
                    sites[current].add((fn,int(number),script.replace("\\","/").split("/")[-1]))
                continue
            current=None
            if MESSAGE.match(line):
                current=re.sub(r"\b\d+#\d+\b","<handle>",line)
                counts[current]+=1
    return counts,sites


def compare(baseline,candidate):
    old,a=collect(baseline)
    new,b=collect(candidate)
    rows=[]
    for msg in sorted(old.keys()|new.keys()):
        x,y=old[msg],new[msg]
        change=("new" if not x else "increased" if y>x else "same" if x==y else
                "reduced" if y else "absent")
        rows.append(dict(message=msg,change=change,baseline=x,candidate=y,
                         baselineSites=sorted(a[msg]),candidateSites=sorted(b[msg])))
    rank=["new","increased","same","reduced","absent"]
    rows.sort(key=lambda r:rank.index(r["change"]))
    return dict(baselineCount=old.total(),candidateCount=new.total(),
                additionalOccurrences=(new-old).total(),diagnostics=rows)


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--baseline",nargs="*",type=Path,default=[])
    cli.add_argument("--candidate",nargs="+",type=Path,required=True)
    opts=cli.parse_args()
    print(json.dumps(compare(opts.baseline,opts.candidate),indent=2))
