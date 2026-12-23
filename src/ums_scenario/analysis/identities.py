"""Only expose identities known to this project, never a path from bank data."""
import re
import xml.etree.ElementTree as ET

from ..frontend.recovery_ast import index
from ..templates import galaxy


def declared_banks(folder):
    """Only bank names declared by this map. The save supplies an index, never a path."""
    if not folder:
        return set()
    path = folder / "BankList.xml"
    if not path.is_file() or path.stat().st_size>4_194_304:
        return set()
    try:
        entries=ET.parse(path).getroot()
    except (OSError,ET.ParseError):
        return set()
    if entries.tag!="BankList":
        return set()
    names={entry.get("Name","") for entry in entries.findall("Bank")}
    return {name for name in names if re.fullmatch(r"[a-zA-Z0-9_]{1,64}",name)
            and not name.lower().startswith("ums")}


def identities(sources, folder):
    names, ids = declared_banks(folder),set()
    for source in sources:
        if not any(n in source for n in ("BankLoad","DoodadFromId")):
            continue
        tree = index(source)
        if tree["errors"]:
            continue
        for owner,fn,literal in tree["identityLiterals"]:
            if owner>=0 and tree["functions"][owner][2].startswith(("UMS","libA55E0401_","ums_")):
                continue
            if fn=="BankLoad":
                match=re.fullmatch(r'"([a-zA-Z0-9_]{1,64})"',literal)
                if match and not match[1].lower().startswith("ums"):
                    names.add(match[1])
            elif fn=="DoodadFromId" and re.fullmatch(r"[0-9]{1,10}",literal):
                if 0<int(literal)<=2147483647:
                    ids.add(int(literal))
    result={}
    if names:
        result["bank"]=sorted(names)
    if ids and folder and (folder/"Objects").is_file():
        try:
            objects=ET.parse(folder/"Objects").getroot()
        except (ET.ParseError, OSError):
            return result
        placed={int(e.get("Id")) for e in objects.iter("ObjectDoodad") if e.get("Id","").isdecimal()}
        valid=sorted(ids & placed)
        if valid:
            result["doodad"]=valid
    return result


def definition(kind,keys):
    if kind=="bank":
        encode=[f'    if (name=="{s}") {{ return {i}; }}' for i,s in enumerate(keys,1)]
        decode=[f'    if (key=={i}) {{ return BankLoad("{s}",player); }}' for i,s in enumerate(keys,1)]
        return galaxy("BankReference").replace("@encode","\n".join(encode)).replace(
            "@decode","\n".join(decode)).replace("@last",str(len(keys)))
    encode=[f'    if (value==DoodadFromId({i})) {{ return {j}; }}' for j,i in enumerate(keys,1)]
    decode=[f'    if (key=={j}) {{ return DoodadFromId({i}); }}' for j,i in enumerate(keys,1)]
    return galaxy("DoodadReference").replace("@encode","\n".join(encode)).replace(
        "@decode","\n".join(decode)).replace("@last",str(len(keys)))
