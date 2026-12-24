"""Capture typed CUser cells independently of global variables and upgrade levels."""
import json
from collections import defaultdict

from ..frontend.recovery_ast import _parser_input, _worker_parser, _vm, _signatures
from ..templates import galaxy

CODECS = {"int":"Int", "fixed":"Real", "color":"Color", "abilcmd":"Command",
          "string":"String", "text":"Text"}


def modifiable(folder):
    """Read both attribute and child-element forms of SC2 CUser declarations."""
    from xml.etree import ElementTree as ET
    if not folder:
        return {}
    def attr(node, key):
        child=node.find(key)
        return node.get(key) or (child.get("value") if child is not None else None)
    fields={}
    for path in sorted(folder.rglob("*.xml")):
        if "gamedata" not in (p.casefold() for p in path.parts) or path.stat().st_size==0:
            continue
        raw=path.read_bytes()
        if b"<CUser " not in raw:
            continue
        try:
            root=ET.fromstring(raw)
        except ET.ParseError:
            continue
        for item in root.findall("CUser"):
            category=item.get("id")
            if not category:
                continue
            for field in item.findall("Fields"):
                name=attr(field,"Id")
                flag=field.find("Flags[@index='Modifiable']")
                if name and flag is not None and flag.get("value")=="1":
                    key=tuple(json.dumps(s,ensure_ascii=False) for s in (category,name))
                    fields[key]=attr(field,"Type")
    return fields


def selectors(source,folder=None):
    if not any(x in source for x in ("UserDataSet","UserDataLoad","UserDataReset")):
        return [], []
    sdk=json.loads(_signatures())["core"]
    names={n for n in sdk if n.startswith(("UserDataSet","UserDataLoad","UserDataReset"))}
    if len(source)>=4*1024*1024:
        vm=_vm()
        vm.set_memory_limit(768*1024*1024)
    else:
        vm,_=_worker_parser()
    result=vm.get("umsCatalogTargets")(_parser_input(source),json.dumps(sorted(names)))
    if result is None:
        return [], ["UserDataReview\tAST diagnostics prevent selector resolution"]
    manifest=modifiable(folder)
    fields=defaultdict(set)
    notices=[]
    for owner,name,args in json.loads(result):
        kind=name.removeprefix("UserDataSet")
        if (not name.startswith("UserDataSet") or len(args)<5 or
            any(a.count('"')!=2 or not a.startswith('"') or not a.endswith('"') for a in (args[0],args[2]))):
            for pair,typ in manifest.items():
                if typ and "UserDataSet"+typ in names and (not name.startswith("UserDataSet") or kind==typ):
                    fields[pair].add(typ)
            notices.append(f"UserDataReview\t{name}\t{owner}\tDynamic selector, load or reset. Local CUser projection only")
            continue
        fields[args[0],args[2]].add(kind)
    rows=[]
    for (category,field), kinds in sorted(fields.items()):
        if (category,field) in manifest and manifest[category,field] not in kinds:
            notices.append(f"UserDataReview\t{category}\t{field}\tWriter differs from catalog type")
            continue
        if len(kinds)!=1:
            notices.append(f"UserDataReview\t{category}\t{field}\tConflicting writer types")
            continue
        kind=next(iter(kinds))
        codec="Pair" if kind=="User" else CODECS[sdk["UserDataGet"+kind][0]]
        rows.append((category,field,kind,codec))
    return rows, notices


def routine(kind,codec):
    args="category,instance,field,j"
    getter=f"UserDataGet{kind}({args})"
    value=f"UMS_Load{codec}(k)"
    save=f"UMS_Save{codec}(k,{getter});"
    check=f"if ({getter}!={value}) {{ return false; }}"
    if codec=="Pair":
        first,second=[f"UserDataGetUser{part}({args})" for part in ("Type","Instance")]
        save=f'UMS_SaveString(k,{first}); UMS_SaveString(k+"I",{second});'
        value='UMS_LoadString(k),UMS_LoadString(k+"I")'
        check=f'if ({first}!=UMS_LoadString(k) || {second}!=UMS_LoadString(k+"I")) {{ return false; }}'
    if codec=="Command":
        check=(f"if (AbilityCommandGetAbility({getter})!=UMS_LoadString(k) || "
               f"AbilityCommandGetCommand({getter})!=UMS_LoadInt(k)) {{ return false; }}")
    if codec=="Color":
        check=" ".join(f"if (ColorGetComponent({getter},{i})!=ColorGetComponent({value},{i})) {{ return false; }}"
                       for i in range(4))
    if codec=="Text":
        check=""  # Localized text handles cannot be compared as plain strings.
    return (galaxy("UserField").replace("@kind",kind).replace("@save",save)
            .replace("@load",f"UserDataSet{kind}({args},{value});").replace("@check",check))


def calls(rows, mode):
    for i,(category,field,kind,_) in enumerate(rows):
        yield (galaxy("UserCall").replace("@kind",kind).replace("@key","UD47."+str(i)+".")
               .replace("@mode",str(mode)).replace("@error","UMS.VerifyError" if mode==2 else "UMS.Block")
               .replace("@exit","return false;" if mode==1 else "return;")
               .replace("@category",category).replace("@field",field))
