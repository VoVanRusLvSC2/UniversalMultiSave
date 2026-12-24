"""Cross-check scalar widget reports against the packed script token stream."""
from collections import Counter
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key


def scalar_widgets(rows):
    result = {}
    for row in rows:
        kind, *items = row.split("\t")
        if kind != "ScalarWidgetFactory":
            continue
        category, path = items[:2]
        key = binding_key(path, category)
        if category not in ("Dialog","Control") or key in result:
            raise ValueError(f"Invalid scalar widget {path}")
        result[key] = (category, path)
    return result


def verify_scalar_widgets(stream, ends, fields):
    names = [t.text for t in stream]
    factories = {"UMSX_Scalar"+key:key for key in fields}
    definitions = {}
    prepare = None
    for i, name in enumerate(names[:-4]):
        if name not in factories and name != "UMS_AutoPrepareFields":
            continue
        if names[i-1] != "void" or names[i+1:i+4] != ["(",")","{"]:
            continue
        if name in definitions:
            raise ValueError(f"Duplicate scalar factory {name}")
        definitions[name] = (i+4, ends[i+3])
        if name == "UMS_AutoPrepareFields":
            prepare = definitions[name]
    if not prepare:
        raise ValueError("Missing prepare pass")
    calls = Counter()
    active = None
    for i in range(*prepare):
        name = names[i]
        if names[i-1]=="=" and name.startswith('"A'):
            active = name.strip('"')
        if name in factories:
            if active!=factories[name] or names[i+1:i+4]!=["(",")",";"]:
                raise ValueError(f"Scalar invocation under wrong bank key {name}")
            calls[name]+=1
    for name,key in factories.items():
        if calls[name]!=1 or name not in definitions:
            raise ValueError(f"Missing scalar callback {name}")
        kind,path = fields[key]
        target = [x.text for x in tokens(path)]
        child = kind=="Control"
        getter = "UMSL47_DialogControlLastCreated" if child else "UMSL47_DialogLastCreated"
        claim = target+["=","UMSL47_Claim","(",f'"{key}"',",",str(child).lower(),",",getter,"(",")",")",";"]
        checked = bound = 0
        for i in range(*definitions[name]):
            if names[i:i+len(claim)]==claim:
                bound+=1
                if not checked:
                    raise ValueError(f"Claim before creation {path}")
            if names[i+1]!="(":
                continue
            fn = names[i].removeprefix("UMSX_")
            if fn not in ("DialogControlCreate","DialogCreate") and not fn.startswith("libNtve_gf_CreateDialogItem"):
                continue
            end = ends[i+1]
            if names[i-2:i]!=["if","("] or names[end+1:end+5]!=["<=","0",")","{"]:
                raise ValueError(f"Unchecked constructor {path}")
            failure = names[end+5:ends[end+4]]
            if '"UMS.VerifyError"' not in failure or failure[-2:]!=["return",";"]:
                raise ValueError(f"Missing constructor failure path {path}")
            if child == (fn!="DialogCreate"):
                checked+=1
        if bound!=1 or checked!=1:
            raise ValueError(f"Incomplete creation and binding {path}")


def verify_source_claims(sources, fields):
    """Check original registrations, including handlers moved into wait workers."""
    expected={}
    for key,(kind,path) in fields.items():
        child=kind=="Control"
        getter="UMSL47_DialogControlLastCreated" if child else "UMSL47_DialogLastCreated"
        expected[f'"{key}"']=([t.text for t in tokens(path)]+["="],
                             ["UMSL47_Claim","(",f'"{key}"',",",str(child).lower(),",",getter,"(",")",")",";"])
    found=set()
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        names=[token.text for token in tokens(source)]
        depth=0
        replay=False
        for i,name in enumerate(names):
            if name=="{":
                if depth==0:
                    replay=(i>=4 and names[i-4]=="void" and names[i-3].startswith("UMSX_Scalar")
                            and names[i-2:i]==["(",")"])
                depth+=1
            elif name=="}":
                depth-=1
            if replay or not depth or name!="UMSL47_Claim" or i+2>=len(names):
                continue
            key=names[i+2]
            if key not in expected:
                continue
            lhs,rhs=expected[key]
            start=i-len(lhs)
            if (start<1 or names[start-1] not in ("{",";","}") or names[start:i]!=lhs or
                    names[i:i+len(rhs)]!=rhs):
                raise ValueError(f"Incorrect source widget claim for {key}")
            found.add(key)
    missing=set(expected)-found
    if missing:
        raise ValueError("Missing source widget claims "+", ".join(sorted(missing)))


def verify_inherited_labels(stream, ends, rows):
    labels=[row.split("\t")[1:3] for row in rows if row.startswith("InheritedLabel\t")]
    if not labels:
        return 0
    fields=scalar_widgets(rows)
    bodies={}
    for i, t in enumerate(stream[:-2]):
        if t.text not in ("UMS_AutoCheckFields","UMS_AutoPrepareFields") or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text=="{":
            bodies[t.text]="".join(a.text for a in stream[brace+1:ends[brace]])
    check=bodies.get("UMS_AutoCheckFields","")
    prepare=bodies.get("UMS_AutoPrepareFields","")
    if len(set(child for child,_ in labels))!=len(labels):
        raise ValueError("Duplicate label reset")
    for child,owner in labels:
        key=binding_key(child,"Control")
        parent=binding_key(owner,"Dialog")
        if fields.get(key)!=("Control",child) or fields.get(parent)!=("Dialog",owner):
            raise ValueError("Unregistered label family "+child)
        record=f'if(!UMSL47_LabelRecord("{key}","{parent}")){{DataTableSetString(true,"UMS.Block","Missing label state {child}");returnfalse;}}'
        reset=(f'k="{key}";if(UMSL47_Owns(k,true,{child})&&(UMSL47_Owns("{parent}",false,{owner})'
               f'&&UMSL47_DialogLive({owner})&&UMSL47_ChildLive({child},{owner}))'
               f'&&DialogControlGetType({child})==c_triggerControlTypeLabel&&UMSL47_LabelReset(k,{child}))'
               f'{{UMSL47_ForgetControl({child});UMSL47_DialogControlDestroy({child});{child}=0;}}')
        replay=f'UMSL47_Widget(k,{child},true,false);UMSL47_LabelApplied(k,{child});'
        if check.count(record)!=1 or prepare.count(reset)!=1 or prepare.count(replay)!=1:
            raise ValueError("Missing or unguarded label reset "+child)
        section=prepare.partition(reset)[2].partition('k="A')[0]
        if replay not in section or f'UMSX_Scalar{key}();' not in section.partition(replay)[0]:
            raise ValueError("Wrong restore order for label "+child)
    return len(labels)
