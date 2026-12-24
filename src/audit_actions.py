"""Check runtime adapter contracts and direct Galaxy call arities against a local SDK."""
import argparse
from collections import Counter
import os
from pathlib import Path
import re
import xml.etree.ElementTree as ET

from ums_scenario.analysis.actions import ACTION_IDS, SCRIPT_ACTIONS, adapter_id
from ums_scenario.analysis.call_graph import functions
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.source import clean


def signatures(text):
    return {name: (ret, *(a.strip().split()[0] for a in params.split(",") if a.strip()))
            for ret,name,params in re.findall(
                r"(?m)^\s*(?:native\s+)?(\w+)\s+(\w+)\s*\(([^();{}]*)\)\s*[;{]",clean(text))
            if ret not in {"return","else"}}


def audit_xml(xml, runtime, sdk, native):
    nodes = {e.get("Id"):e for e in xml.iter("Element") if e.get("Type")=="FunctionDef"}
    for name, key in ACTION_IDS.items():
        ref = native.find(f".//Element[@Type='FunctionDef'][@Id='{key}']")
        wrapper = nodes[adapter_id(name)]
        def shape(node):
            return ([p.get("Id") for p in node.findall("Parameter")],
                    [(e.tag,e.attrib) for e in node.findall("ReturnType/*")])
        if shape(ref)!=shape(wrapper):
            raise ValueError(f"{name} has a different GUI signature")
        sig=runtime["UMSX_"+name]
        # GUI events supply the owning trigger implicitly. Galaxy declares it.
        event=ref.find("FlagEvent") is not None
        if event != (wrapper.find("FlagEvent") is not None) or (event and sig[1:2]!=("trigger",)):
            raise ValueError(f"{name} has a different event binding")
        if len(sig)-1!=len(ref.findall("Parameter"))+int(event) or (name in sdk and sig!=sdk[name]):
            raise ValueError(f"{name} has a different Galaxy signature")
    for name in set(SCRIPT_ACTIONS)-ACTION_IDS.keys():
        if name not in sdk or runtime.get("UMSX_"+name)!=sdk[name]:
            raise ValueError(f"{name} has no matching Galaxy-only adapter signature")
    print("GUI adapters",len(ACTION_IDS),"with matching SDK signatures",len(ACTION_IDS.keys() & sdk.keys()))


def audit_getters(source):
    """Require explicit review of new generic dialog property reads in UMS."""
    allowed={("Text","Text"),("String","EditText"),("Fixed","Value"),("Bool","Checked")}
    stream=list(tokens(source))
    ends=pairs(stream)
    guard=tuple(t.text for t in tokens(
        "kind=DialogControlGetType(id); if ((kind==c_triggerControlTypeSlider || "
        "kind==c_triggerControlTypeProgressBar) && UMSX_StandardControl(id)) {"))
    reviewed=[]
    for i,token in enumerate(stream[:-1]):
        if token.text=="{" and i+1>=len(guard) and stream[i-1].text==")":
            if tuple(t.text for t in stream[i+1-len(guard):i+1])==guard:
                reviewed.append((i,ends[i]))
        if not token.text.startswith("DialogControlGetPropertyAs") or stream[i+1].text!="(":
            continue
        j=i+2
        stop=ends[i+1]
        while j<stop and stream[j].text!=",":
            j=ends.get(j,j)+1
        if (token.text=="DialogControlGetPropertyAsFixed" and j==i+3 and stream[i+2].text=="id"
                and j+2<stop and stream[j+2].text=="," and stream[j+1].text in
                ("c_triggerControlPropertyMinValue","c_triggerControlPropertyMaxValue")
                and any(start<i<end for start,end in reviewed)):
            continue
        if (j+2>=stop or stream[j+2].text!="," or
                (token.text.removeprefix("DialogControlGetPropertyAs"),
                 stream[j+1].text.removeprefix("c_triggerControlProperty")) not in allowed):
            raise ValueError(f"Unreviewed dialog property read on line {token.line}")


def audit_calls(source, sdk):
    definitions=list(functions(source))
    arity={name:len(sig)-1 for name,sig in sdk.items()}
    for fn in definitions:
        arity[fn.name]=len([v for v in fn.arguments.split(",") if v.strip()])
    unknown=Counter()
    checked=0
    errors=[]
    for fn in definitions:
        stream=list(tokens(fn.body))
        ends=pairs(stream)
        for i,item in enumerate(stream[:-1]):
            name=item.text
            if (item.kind!="name" or stream[i+1].text!="(" or
                    name in {"if","for","while","switch","return"}):
                continue
            if name not in arity:
                unknown[name]+=1
                continue
            j=i+2
            stop=ends[i+1]
            count=int(j<stop)
            while j<stop:
                if stream[j].text==",":
                    count+=1
                j=ends.get(j,j)+1
            if count!=arity[name]:
                errors.append((fn.name,name,count,arity[name]))
            checked+=1
    return checked,unknown,errors


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk",type=Path,help="Directory containing natives.galaxy")
    parser.add_argument("scripts",nargs="*",type=Path)
    parser.add_argument("--report",type=Path,help="Verify the matching UMS Setup TSV before auditing")
    parser.add_argument("--role",choices=("Edit","Game"),default="Game")
    parser.add_argument("--library-root",type=Path,action="append",default=[],
                        help="Resolve additional read-only library declarations under this directory")
    args=parser.parse_args()
    if args.report and len(args.scripts)!=1:
        parser.error("--report requires one MapScript.galaxy")
    sdk={}
    for file in ("natives.galaxy","AI.galaxy","NativeLib.galaxy"):
        if (args.sdk/file).exists():
            sdk.update(signatures((args.sdk/file).read_text("utf-8-sig")))
    mod=Path(__file__).parent/"UniversalMultiSave.SC2Mod"
    supplemental=Path(os.environ["NATIVE"]).with_name("natives_missing.galaxy")
    if supplemental.is_file():
        for key,value in signatures(supplemental.read_text("utf-8-sig")).items():
            sdk.setdefault(key,value)
    # Different campaign versions can declare the same symbol. Only accept
    # a unique external signature, and never shadow a core SDK declaration.
    extra={}
    for root in args.library_root:
        if not root.is_dir():
            parser.error(f"Missing library directory: {root}")
        for path in sorted(root.rglob("*.galaxy")):
            for name, signature in signatures(path.read_text("utf-8-sig")).items():
                if name not in sdk:
                    extra.setdefault(name,set()).add(signature)
    if extra:
        ambiguous=sorted(name for name,choices in extra.items() if len(choices)>1)
        sdk.update({name:next(iter(choices)) for name,choices in extra.items() if len(choices)==1})
        print("Ambiguous external signatures omitted",len(ambiguous))
    code=(mod/"Base.SC2Data/LibA55E0401.galaxy").read_text("utf-8-sig")
    audit_getters(code)
    runtime=signatures(code)
    print("SDK declarations",len(sdk))
    audit_xml(ET.parse(mod/"Triggers"),runtime,sdk,ET.parse(os.environ["NATIVE"]))
    failed=False
    for script in args.scripts:
        if args.report:
            from ums_scenario.analysis.evidence import verify
            if script.name.lower()!="mapscript.galaxy":
                parser.error("--report requires MapScript.galaxy")
            evidence=verify(script.parent,args.report,args.role)
            print("Matched",args.role,len(evidence["files"]),"files. External includes:",evidence["externalIncludes"])
        if script.name.lower()=="mapscript.galaxy":
            from scenario_bind import local_sources
            files,external=local_sources(script.parent)
            source="\n".join(files.values())
            print("Local Galaxy files",len(files),"external include references",external)
        else:
            source=script.read_text("utf-8-sig")
        checked,unknown,errors=audit_calls(source,sdk)
        print(script, "checked",checked,"unresolved",sum(unknown.values()),"arity mismatches",len(errors))
        if unknown:
            print("Unresolved names", sorted(unknown))
        if errors:
            print("Mismatches",errors[:20])
            failed=True
    raise SystemExit(int(failed))
