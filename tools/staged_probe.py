"""Build private SC2 test copies and compare real checkpoint observations."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re
import shutil
import sys
import tempfile
import xml.etree.ElementTree as ET

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.frontend.recovery_ast import index
from map_io.archive import stage_map
from ums_scenario.pack import pack_map

PROBES = Path(__file__).with_name("probes")


def template(name):
    return (PROBES / (name+".galaxy")).read_text("utf-8-sig")


def attach(source, tag, body, clean):
    if not re.fullmatch(r"[a-zA-Z0-9_]+", tag):
        raise ValueError("Invalid probe id")
    if clean and ("load_UMS" in source or "libA55E0401" in source):
        raise ValueError("Expected an original map")
    name = "qa47Baseline" if clean else "qa47Probe"
    if name in source or index(body)["errors"]:
        raise ValueError("Invalid or duplicate probe")
    matches = list(re.finditer(r"\bvoid\s+InitMap\s*\(\s*\)\s*\{",source))
    if len(matches)!=1:
        raise ValueError("No unique InitMap")
    start = matches[0].start()
    tail = source[start:]
    tree = index(tail)
    if tree["errors"] or not tree["functions"]:
        raise ValueError("Invalid map entry point")
    end = tree["functions"][0][1]
    expected = "InitTriggers()" if clean else "TriggerAddEventMapInit(gt_UMSStart)"
    sites = [b for a,b,*_ in tree["calls"] if b<=end and re.sub(r"\s+","",tail[a:b])==expected]
    if len(sites)!=1 or not tail[sites[0]:].lstrip().startswith(";"):
        raise ValueError("Missing or ambiguous initializer "+expected)
    at = tail.index(";",sites[0])+1
    return (source[:start]+body.replace("@TAG",tag)+"\n"+tail[:at]+
            '\n    TriggerAddEventMapInit(TriggerCreate("'+name+'"));'+tail[at:])


def baseline(source,tag):
    return attach(source,tag,template("baseline"),True)


def instrument(source,tag,*,payload=False,regions=False,clocks=False):
    body = template("staged")
    if clocks:
        body = body.replace("// @clock-code",template("clocks")).replace(
            "// @clock-sample",'qa47Clocks(phase+"Timers");')
    if payload:
        body = body.replace("// @payload-functions",template("payload")).replace(
            "// @payload-start",'BankValueSetFromInt(qa47Log,phase+"Payload","count",0);').replace(
            "// @payload-member","qa47Payload(member,phase);")
    if regions:
        if not all(name in source for name in ("UMSW_SaveRegion","UMSW_LoadRegion","UMSW_ValidRegion","uw47SameBankSession")):
            raise ValueError("Missing region adapter")
        for key,text in {
            "declarations":"region qa47Held; region qa47Old;",
            "save":'    if (r) { UMSW_SaveRegion("QA47Held",qa47Held); }',
            "load":'    if (r) { qa47Held=UMSW_LoadRegion("QA47Held"); }',
            "sample":'    if (qa47Held!=null) { BankValueSetFromFlag(qa47Log,phase,"aliasMatch",qa47Held==qa47Old); BankValueSetFromFlag(qa47Log,phase,"within",RegionContainsPoint(qa47Held,Point(54.0,50.0))); }',
            "before":"    qa47Held=RegionCircle(Point(50.0,50.0),2.0); qa47Old=qa47Held;",
            "changed":"    qa47Held=RegionCircle(Point(50.0,50.0),5.0);",
            "bind":"",
        }.items():
            body=body.replace("// @region-"+key,text)
    return attach(source,tag,body,False)


def prepare(source,dest,*,payload=False,regions=False,clocks=False,original=False):
    if dest.exists() or dest.suffix.lower()!=".sc2map":
        raise ValueError("Provide a new private .SC2Map path")
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        work=Path(tmp)
        components=work/"Probe.SC2Map"
        stage_map(source,components)
        script=components/"MapScript.galaxy"
        inject=baseline if original else instrument
        flags={k:True for k,v in (("payload",payload),("regions",regions),("clocks",clocks)) if v}
        script.write_text(inject(script.read_text("utf-8-sig"),dest.stem,**flags),encoding="utf-8",newline="\n")
        packed=pack_map(components,work,stage_map,print)
        packed.rename(dest)


def samples(path):
    result={}
    for section in ET.parse(path).findall("Section"):
        name=section.attrib["name"]
        if name in result:
            raise ValueError("Duplicate sample "+name)
        row=result[name]={}
        for item in section.findall("Key"):
            key=item.attrib["name"]
            if key in row or len(item)!=1 or len(item[0].attrib)!=1:
                raise ValueError("Ambiguous observation "+key)
            row[key]=next(iter(item[0].attrib.values()))
    return result

def payload_signature(row,refs):
    parts=row.split()
    try:
        parts[0]=refs.get(parts[0],"tag_"+parts[0])
        cursor=4
        if int(parts[3])<0:
            return None
        for _ in range(int(parts[3])):
            _,_,kind=parts[cursor].rsplit(":",2)
            cursor+=1
            if kind=="2":
                parts[cursor]=refs[parts[cursor]]
                cursor+=1
            elif kind=="1":
                cursor+=2
            elif kind!="0":
                return None
        return " ".join(parts) if cursor==len(parts) else None
    except (IndexError,ValueError,KeyError):
        return None


PHASES=("Before","Saved","Changed","Restored","Later")


def clock_issues(data,slot):
    issues=[]
    rows=[data.get(slot+p+"Timers",{}) for p in PHASES]
    before,saved,changed,restored,later=rows
    keys={k for k in saved if k.startswith("WaveClock")}
    for phase,row in zip(PHASES,rows):
        if not keys or row.get("clocks")!=str(len(keys)) or keys!={k for k in row if k.startswith("WaveClock")}:
            issues.append(f"{slot} invalid timer sample at {phase}")
    try:
        if not int(restored["timerCount"])==int(restored["timerOK"])>=len(keys):
            issues.append(f"{slot} incomplete timer verification")
        for key in sorted(keys):
            t=[float(row[key]) for row in rows]
            periods=[float(row["period"+key]) for row in rows]
            if not all(math.isfinite(v) and v>=0 for v in t+periods) or min(periods)<=0 or len(set(periods))!=1:
                issues.append(f"{slot} inconsistent period for {key}")
            if not (t[0]==t[1]==t[3] and t[2]==t[4]):
                issues.append(f"{slot} remaining time mismatch for {key}")
            a,b,c,e=(int(row["ticks"+key]) for row in rows[1:])
            if not (0<=a<=b==c<=e and b-a==e-c):
                issues.append(f"{slot} inconsistent event counts for {key}")
        for key in sorted(k[4:] for k in saved if k.startswith("left")):
            for a,b in ((saved,restored),(changed,later)):
                for prop in ("left","paused","duration","elapsed"):
                    x,y=float(a[prop+key]),float(b[prop+key])
                    if not math.isfinite(x) or x!=y:
                        issues.append(f"{slot} timer {key} {prop} {x} != {y}")
        native=[data.get(slot+p+"Native") for p in PHASES]
        if any(native):
            if not all(native) or any(row.keys()!=native[0].keys() for row in native):
                issues.append(f"{slot} incomplete native timer coverage")
            else:
                for k in native[0]:
                    _,a,b,c,e=[int(row[k]) for row in native]
                    if (k.startswith("on") and len({a,b,c,e})!=1) or b-a!=e-c:
                        issues.append(f"{slot} native timer drift {k}")
    except (KeyError,ValueError,TypeError):
        issues.append(f"{slot} malformed timer evidence")
    return issues


def expected_mutation(expectations,field):
    if not field or not isinstance(expectations,dict):
        raise ValueError("A mutation field requires explicit phase expectations")
    pairs={}
    for slot in "123":
        a,b,c,e=[expectations.get(slot+p,{}).get(field) for p in PHASES[1:]]
        if not all(isinstance(v,str) for v in (a,b,c,e)) or a==b or (a,b)!=(c,e):
            raise ValueError(f"{slot}.{field} needs a change, rollback and repeated change")
        pairs[slot]=(a,b)

    def verify(slot,saved,changed):
        actual=(saved.get(field),changed.get(field))
        return [] if actual==pairs[slot] else [f"{slot}.{field} expected {pairs[slot]}, got {actual}"]
    return verify


def compare(data,mutation=None,*,expectations=None,replay=(),payload=False,regions=False,clocks=False):
    issues=[]
    differences={}
    payload_differences={}
    times=[]
    markers=[]
    clock_summary={}
    if expectations is not None:
        if not isinstance(expectations,dict) or not expectations:
            raise ValueError("Expected non-empty phase observations")
        for phase,checks in expectations.items():
            if not checks or not isinstance(checks,dict):
                raise ValueError("Missing checks")
            for key,expected in checks.items():
                actual=data.get(phase,{}).get(key)
                if not isinstance(expected,str):
                    raise ValueError("Expected string")
                if actual!=expected:
                    issues.append(f"{phase}.{key} expected {expected!r}, got {actual!r}")
    for spec in replay:
        slot,field=spec.split(".",1)
        vals=[data.get(slot+p,{}).get(field) for p in PHASES[1:]]
        if None in vals or vals[0]==vals[1] or vals[:2]!=vals[2:]:
            issues.append(f"{spec} invalid replay {vals}")
    for slot in "123":
        if regions:
            for phase in (*PHASES,"Settled"):
                row=data.get(slot+phase,{})
                if (row.get("aliasMatch"),row.get("within"))!=(("0","1") if phase=="Changed" else ("1","0")):
                    issues.append(f"{slot}{phase} region identity or geometry mismatch")
        if clocks:
            errors=clock_issues(data,slot)
            issues.extend(errors)
            if not errors:
                a,b,c,e=[data[slot+p+"Timers"] for p in PHASES[1:]]
                ticks=[k for k in a if k.startswith("ticksWaveClock")]
                clock_summary[slot]=dict(observed=len(ticks),registeredTimersVerified=int(c["timerOK"]),
                    ticksBefore=sum(int(b[k])-int(a[k]) for k in ticks),
                    ticksAfter=sum(int(e[k])-int(c[k]) for k in ticks))
        names=[slot+p for p in PHASES]
        for n in names:
            if n not in data:
                issues.append(f"{n} missing")
            elif data[n].get("error")!="":
                issues.append(f"{n} error {data[n].get('error')}")
            elif n!=names[0] and data[n].get("slot")!=slot:
                issues.append(f"{n} wrong slot")
        if any(n not in data for n in names):
            continue
        before,saved,changed,restored,later=[data[n] for n in names]
        t=[float(data[n]["mission"]) for n in names]
        if not (0<t[0]==t[1]==t[3] and t[2]>t[1] and t[4]>t[3] and all(map(math.isfinite,t))):
            issues.append(f"{slot} invalid rollback or continuation")
        if times and t[0]<times[-1][4]:
            issues.append(f"{slot} precedes previous probe")
        if clocks and t[2]!=t[4]:
            issues.append(f"{slot} unequal timer replay windows")
        times.append(t)
        if any("marker" in row for row in data.values()):
            base=int(slot)*100+17
            sequence=[data[n].get("marker") for n in names]
            markers.append(sequence)
            if sequence!=list(map(str,(base,base,base+21,base,base+1))):
                issues.append(f"{slot} scenario callback failed {sequence}")

        if payload or any(n.endswith("Payload") for n in data):
            signatures=[]
            raw=[]
            for phase in ("Before","Saved","Restored"):
                rows=data.get(slot+phase+"Payload",{})
                orders=sorted(v for k,v in rows.items() if k!="count")
                if rows.get("count")!=str(len(orders)) or any(not v or "?" in v for v in orders):
                    issues.append(f"{slot} incomplete payload sample at {phase}")
                raw.append(orders)
                refs=data.get(slot+phase+"Refs",{})
                resolved=[payload_signature(row,refs) for row in orders]
                if (phase!="Before" and None in resolved) or len(set(refs.values()))!=len(refs):
                    issues.append(f"{slot} invalid payload references or orders at {phase}")
                signatures.append(sorted(s for s in resolved if s))
            for phase,left,right in [("Before",raw[1],raw[0]),("Restored",signatures[1],signatures[2])]:
                expected,actual=Counter(left),Counter(right)
                if expected!=actual:
                    issues.append(f"{slot} payload changed at {phase}")
                    payload_differences[slot+phase]={"missing":dict(expected-actual),"unexpected":dict(actual-expected)}
        reference=data.get(slot+"SavedTypes")
        if any(n.endswith("Types") for n in data):
            for phase in ("Before","Saved","Restored"):
                sample=data[slot+phase]
                table=data.get(slot+phase+"Types",{})
                totals=[0]*16
                for key,value in table.items():
                    owner,sep,kind=key.partition("_")
                    if not (sep and kind and owner.startswith("P") and owner[1:].isdigit()
                            and int(owner[1:])<16 and value.isdigit() and int(value)>0):
                        issues.append(f"{slot} invalid unit type at {phase}")
                        continue
                    totals[int(owner[1:])]+=int(value)
                if any(str(n)!=sample.get(f"units{i}") for i,n in enumerate(totals)):
                    issues.append(f"{slot} incomplete type census at {phase}")
        if reference:
            for suffix in ("Before","Restored","Settled","Changed","Later"):
                snapshot=data.get(slot+suffix+"Types",{})
                changes={k:[int(reference.get(k,0)),int(snapshot.get(k,0))]
                         for k in sorted(reference.keys()|snapshot.keys()) if reference.get(k)!=snapshot.get(k)}
                if changes:
                    differences[slot+suffix]=changes
                    if suffix in ("Before","Restored"):
                        issues.append(f"{slot} unit types changed at {suffix}")
        if mutation is not None:
            issues.extend(mutation(slot,saved,changed))
        else:
            amount=int(saved["minerals"])
            expected=amount-37 if amount>=37 else amount+37
            if changed.get("minerals")!=str(expected):
                issues.append(f"{slot} control value expected {expected}, got {changed.get('minerals')}")
        required={"minerals","gas","mask","fog",*(f"units{i}" for i in range(16))}
        observed=set(before)|set(saved)|set(restored)
        for field in sorted(required | (observed-{"marker","mission","slot","error"})):
            values=[a.get(field) for a in (before,saved,restored)]
            if None in values or len(set(values))!=1:
                issues.append(f"{slot} {field} before / saved / restored {values}")
    for end in ("Complete","Final"):
        if data.get(end,{}).get("slot")!="3" or data[end].get("error")!="":
            issues.append("incomplete driver or wrong slot at "+end)
    return dict(times=times,markers=markers,clocks=clock_summary,discrepancies=issues,
                unitTypeDifferences=differences,payloadDifferences=payload_differences)


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source",type=Path)
    cli.add_argument("--output",type=Path)
    for name in ("clocks","payload","regions","baseline"):
        cli.add_argument("--"+name,action="store_true")
    cli.add_argument("--expectations",type=Path)
    cli.add_argument("--mutation-field")
    cli.add_argument("--replay",action="append",default=[])
    args=cli.parse_args()
    if args.baseline and (args.clocks or args.payload or args.regions or not args.output):
        cli.error("Use --baseline with --output and a clean source")
    if args.output:
        if args.replay or args.expectations or args.mutation_field:
            cli.error("Comparison options require recorded evidence")
        prepare(args.source,args.output,payload=args.payload,regions=args.regions,clocks=args.clocks,original=args.baseline)
    else:
        expected=json.loads(args.expectations.read_text("utf-8-sig")) if args.expectations else None
        mutation=expected_mutation(expected,args.mutation_field) if args.mutation_field else None
        result=compare(samples(args.source),mutation=mutation,expectations=expected,replay=args.replay,
                       payload=args.payload,regions=args.regions,clocks=args.clocks)
        print(json.dumps(result,indent=2))
        sys.exit(int(bool(result["discrepancies"])))
