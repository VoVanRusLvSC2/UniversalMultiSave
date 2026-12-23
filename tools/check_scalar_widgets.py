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
