"""Audit shared window aliases independently of the shared child codecs."""
import re

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(stream, ends, rows, factories):
    windows = {}
    for row in rows:
        if not row.startswith("SharedWindow49\t"):
            continue
        _, kind, path, width = row.split("\t")
        if (kind!="Dialog" or factories.get(path)!=("Dialog","-","DialogCreate")
                or not width.isdecimal() or (not 2<=int(width)<=30 if path.endswith("[i0]")
                    else width!="1" or not path.isidentifier())):
            raise ValueError(f"Bad shared window {path}")
        name = "UMSF49_SharedWindow"+binding_key(path,kind)
        if name in windows:
            raise ValueError(f"Repeated shared window {path}")
        windows[name] = path,int(width)
    certificates = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
                    and "\tClosed shared window." in r}
    retired = {}
    for row in rows:
        if not row.startswith("SharedRetire49\t"):
            continue
        _,kind,path,callback,count=row.split("\t")
        root=path.removesuffix("[i0]")
        children={field for field,(_,owner,_) in factories.items() if owner==root}
        trigger=f"\tSingle startup binding {callback}, TriggerAddEventMapInit."
        if (kind!="Dialog" or path not in certificates or path in retired or not callback
                or sum(r.startswith("Supported\ttrigger\t") and trigger in r for r in rows)!=1
                or str(len(children))!=count or not all(
                    f"SharedOwnerCheck\tControl\t{child}\t{path}" in rows for child in children)):
            raise ValueError(f"Incomplete shared window family {path}")
        retired[path]=children
    if retired.keys()!=certificates or not certificates <= {path for path,_ in windows.values()}:
        raise ValueError("Missing shared retirement proof")
    if not windows:
        if any(t.text.startswith("UMSF49_SharedWindow") for t in stream):
            raise ValueError("Missing shared window claims")
        return

    phases = ("UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoPrepareFields","UMS_AutoRestore")
    bodies = {}
    for i, t in enumerate(stream[:-2]):
        if t.text not in windows and t.text not in phases:
            continue
        if not i or stream[i-1].text not in {"void","bool"} or stream[i+1].text!="(":
            continue
        brace = ends[i+1]+1
        if stream[brace].text!="{":
            continue
        if t.text in bodies:
            raise ValueError("Repeated shared window routine "+t.text)
        body = [word.text for word in stream[brace:ends[brace]+1]]
        if t.text in phases:
            body = [re.sub(r"^umsLocal_(k|p|mask|i0)_*$",r"\1",word) for word in body]
        bodies[t.text] = "".join(body)

    for name,(path,width) in windows.items():
        key = binding_key(path,"Dialog")
        template = galaxy("SharedWindow49")
        if width == 1:
            if path not in retired:
                raise ValueError(f"Unclosed scalar window {path}")
            template = template.replace("@root[slot]", "@root")
        template = (template.replace("@key",key)
                    .replace("@width",str(width)).replace("@limit",str(1<<width))
                    .replace("@root",path.removesuffix("[i0]")))
        expected = "".join(t.text for t in tokens(template))
        raw="{"+expected.split("{",1)[1]
        indexed=raw.replace("DataTableSetString(true,channel,",
                            "DataTableSetString(true,UMSX_TableKey(channel),")
        if bodies.get(name) not in (raw,indexed):
            raise ValueError(f"Altered shared window validator {path}")
        if path in retired:
            if width == 1:
                verify_scalar_members(rows, bodies, path, key, retired[path])
            var="umsFuture"+key
            prepare=bodies.get("UMS_AutoPrepareFields","")
            retain=f"if(mask==0&&p>0){{{var}=p;}}"
            destroy=f'if({var}>0){{UMS_RegisterDialog("{key}",0);UMSX_DialogDestroy({var});}}'
            if (prepare.count(retain)!=1 or prepare.count(destroy)!=1
                    or prepare.find(retain)<prepare.find(f'k="{key}";')
                    or prepare.find(retain)>prepare.find(f"{name}(2,p,mask)")
                    or prepare.find(destroy)<prepare.find(f"{name}(2,p,mask)")
                    or any(not 0<=prepare.find(child+"=p;")<prepare.find(destroy) for child in retired[path])):
                raise ValueError(f"Unsafe shared retirement {path}")
        for phase,fn in enumerate(phases):
            body = bodies.get(fn,"")
            begin = f'k="{key}";'
            guard = f"if(!{name}({phase},p,mask))"+"{return"+("false" if phase==1 else "")+";}"
            segment = body.partition(begin)[2].split('k="A',1)[0]
            if (body.count(guard)!=1 or guard not in segment or f"while(i0<{width})" not in segment
                    or "p="+path+";" not in segment):
                raise ValueError(f"Missing shared window check {path} in {fn}")


def verify_scalar_members(rows, bodies, host, key, members):
    """The host cannot be removed if even one published child is unverified."""
    buttons = {r.split("\t")[2] for r in rows if r.startswith("BroadcastButton50\tControl\t")
               and r.split("\t")[3] == host}
    art = {r.split("\t")[2] for r in rows if r.startswith("SharedArtwork49\tControl\t")
           and r.split("\t")[3] == host}
    if not buttons or members != buttons | art or buttons & art:
        raise ValueError(f"Invalid scalar window roster {host}")
    for child in members:
        child_key = binding_key(child, "Control")
        start = f'k="{child_key}";'
        checks = bodies.get("UMS_AutoCheckFields", "").partition(start)[2].split('k="A',1)[0]
        if (f'(mask==0&&UMS_LoadInt("{key}Slots47")>1)' not in checks
                or f'(mask>0&&UMS_LoadInt("{key}Slots47")<=1)' not in checks):
            raise ValueError(f"Missing scalar window membership {child}")
