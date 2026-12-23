"""Preserve local visual constructors without replaying gameplay or random calls."""
import json
import re

from ..analysis.liveness import live_after_wait
from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..source import clean


class ModelPlans(dict):
    def __init__(self):
        super().__init__()
        self.temporaries=[]
        self.bindings={}
        self.cells=[]


def offset_plans(vm,actions,locals_,lines,result,live):
    """Only track pure named attachments with a constant placed parent."""
    if "ActorFromActor" not in actions or "AttachModelOffset" not in actions:
        return
    from .locals import array_indices
    text=_parser_input("bool Test(){\n"+actions+"\n}")
    for base,events in json.loads(vm.get("umsOffsetBindings")(text)):
        shape=locals_.get(base,"")
        if base not in live or not re.fullmatch(r"\[\d+\]",shape):
            continue
        if any(k.startswith(base+"[") for k in result):
            raise ValueError("ambiguous actor identity")
        slots=set(array_indices(shape))
        key="uwModel47_named"+str(events[0][0])
        color=key+"Color"
        result.temporaries.extend([f"int{shape} {key};",f"string{shape} {color};"])
        for line,index,event,payload,lookup,statement in events:
            if lines[line-1].strip()!=statement:
                raise ValueError("ambiguous named actor statement")
            sub="["+index+"]"
            if event=="create":
                if sub not in slots or lines[line-2].strip()!=payload+";":
                    raise ValueError("invalid named actor factory")
                var=base+sub
                if var not in result:
                    result[var]=[]
                    result.cells.extend([("int",key+sub),("string",color+sub)])
                    result.bindings[var]=(key+sub,color+sub,[])
                result.bindings[var][2].append((line,payload,lookup))
                lines[line-1]+=f'\n{key}{sub}={line};\n{color}{sub}="";'
            elif payload=='"Destroy Immediate"':
                lines[line-1]+=f"\n{key}{sub}=0;"
            else:
                lines[line-1]+=f"\n{color}{sub}={payload};"


def index_model(result,lines,base,shape,var,assignment,line,args,call):
    """Freeze a computed destination once, after all constructor arguments.
    Serialize the last realized factory for each array element independently.
    """
    from .locals import array_indices
    if not re.fullmatch(r"\[\d+\]",shape) or not re.fullmatch(r"\[[^;\[\]]+\]",var[len(base):]):
        raise ValueError("unresolved actor subscript")
    if not re.fullmatch(r"\s*"+re.escape(var)+r"\s*=\s*libNtve_gf_ActorLastCreated\(\);",lines[assignment-1]):
        raise ValueError("noncanonical actor assignment")
    cursor=f"uwModel47_index{line}"
    result.temporaries.append(f"int {cursor};")
    setup=[cursor+"="+var[len(base)+1:-1]+";",base+"["+cursor+"]=libNtve_gf_ActorLastCreated();"]
    for kind,name in args:
        typ="unit" if kind=="visualunit" else kind
        result.temporaries.extend([f"{typ} {name};",f"{typ}{shape} {name}Cells;"])
        setup.append(f"{name}Cells[{cursor}]={name};")
    lines[assignment-1]="\n".join(setup)
    for index in array_indices(shape):
        replay=call
        stored=[]
        for kind,name in args:
            cell=name+"Cells"+index
            replay=re.sub(r"\b"+name+r"\b",cell,replay)
            stored.append((kind,cell))
        result[base+index]=[(line,stored,replay)]


def model_plans(actions, declarations):
    if ("libNtve_gf_ActorLastCreated" not in actions and "AttachModelOffset" not in actions) or "actor" not in declarations:
        return actions, {}
    vm, _ = _worker_parser()
    info = vm.get("umsModels")(_parser_input("bool Test(){\n"+actions+"\n}"))
    if not info:
        return actions, {}
    candidates = json.loads(info)
    if (not candidates and "AttachModelOffset" not in actions) or "uwModel47" in actions+declarations:
        return actions, {}
    from .locals import array_indices
    locals_ = {}
    for shape,base in re.findall(r"(?m)^\s*actor((?:\[\d+\])*)\s+(\w+)\s*;",clean(declarations)):
        locals_[base] = shape
    lines = actions.splitlines()
    result = ModelPlans()
    live = live_after_wait(actions)
    for var,line,constructor,inputs,messages,base,assignment,post,*branches in candidates:
        if base not in locals_ or base not in live:
            continue
        shape = locals_[base]
        if assignment and sum(c[5]==base for c in candidates)!=1:
            raise ValueError("mixed dynamic visual factories")
        if not assignment and ((shape and var[len(base):] not in array_indices(shape)) or (not shape and var!=base)):
            raise ValueError("invalid actor index")
        kinds = ("unit","string","string") if constructor.endswith("ToUnit") else ("string","point")
        host=""
        if constructor=="libNtve_gf_AttachModelToActor":
            host=inputs[0]+","
            inputs=inputs[1:]
            kinds=("string","string")
        if len(inputs)!=len(kinds) or not lines[line-1].strip().startswith(constructor+"("):
            raise ValueError("unexpected visual factory")
        args = [("visualunit" if k=="unit" else k, f"uwModel47_{line}_{i}") for i,k in enumerate(kinds)]
        call = constructor+"("+host+",".join(name for _,name in args)+");"
        lines[line-1] = "\n".join([*(v+"="+e+";" for (_,v),e in zip(args,inputs)),call])
        if branches:
            # Mutually exclusive selector arms write into a shared temporary.
            # Only the selected argument expressions execute in the original loop.
            choices=branches[0]
            slots={n for _,_,n in choices}
            if (len(slots)!=len(choices) or not re.fullmatch(r"\[\d+\]",shape)
                    or slots not in (set(range(int(shape[1:-1]))),set(range(1,int(shape[1:-1]))))):
                raise ValueError("incomplete indexed visual constructor")
            for number,params,_ in choices[1:]:
                if not lines[number-1].strip().startswith(constructor+"("):
                    raise ValueError("unexpected conditional model origin")
                lines[number-1]="\n".join([*(v+"="+e+";" for (_,v),e in zip(args,params)),call])
        for number,expression,op in messages:
            if not lines[number-1].strip().startswith(op+"("):
                raise ValueError("unexpected actor message span")
            capture=f"uwModel47_msg{number}"
            args.append(("string" if op=="ActorSend" else "fixed",capture))
            send=f"{op}(libNtve_gf_ActorLastCreated(),{capture});"
            lines[number-1]=f"{capture}={expression};\n{send}"
            call+=" "+send
        for number,expression,op in post:
            if op=="team":
                capture=f"uwModel47_team{line}"
                args.append(("string",capture))
                for site, tint in expression:
                    if not lines[site-1].strip().startswith("ActorSend("):
                        raise ValueError("unexpected visual branch span")
                    lines[site-1]=f"{capture}={tint};\nActorSend({var},{capture});"
                call+=f" ActorSend(libNtve_gf_ActorLastCreated(),{capture});"
                continue
            if not lines[number-1].strip().startswith(op+"("):
                raise ValueError("unexpected visual property span")
            if op=="ActorSend":
                capture=f"uwModel47_msg{number}"
                args.append(("string",capture))
                lines[number-1]=f"{capture}={expression};\n{op}({var},{capture});"
                expression=capture
            call+=f" {op}(libNtve_gf_ActorLastCreated(),{expression});"
        if assignment:
            index_model(result,lines,base,shape,var,assignment,line,args,call)
            if branches:
                # A non-player sentinel may have no factory. Never reuse the
                # previous player's model arguments for the sentinel cell.
                lines[assignment-1]+="\n"+args[1][1]+"=null;"
        else:
            result.setdefault(var,[]).append((line,args,call))
    offset_plans(vm,actions,locals_,lines,result,live)
    for variants in result.values():
        if len(variants)>1:
            for n,(line,args,call) in enumerate(variants,1):
                lines[line-1]+=f"\nuwModel47_kind{variants[0][0]}={n};"
    return "\n".join(lines),result


def model_locals(plans, locals_, data):
    locals_.extend(getattr(plans,"temporaries",()))
    data.extend(getattr(plans,"cells",()))
    for var,variants in plans.items():
        if ("actor",var) not in data:
            raise ValueError("unbound visual constructor")
        if len(variants)>1:
            discriminator=f"uwModel47_kind{variants[0][0]}"
            locals_.append(f"int {discriminator};")
            data.append(("int",discriminator))
        for _,args,_ in variants:
            for kind,name in args:
                if "[" not in name:
                    locals_.append(("unit" if kind=="visualunit" else "fixed" if kind=="until" else kind)+" "+name+";")
                data.append((kind,name))


def replay_models(plans,fields):
    for var,variants in plans.items():
        slot = dict(fields)[var]
        if var in getattr(plans,"bindings",{}):
            key,color,choices=plans.bindings[var]
            for line,constructor,lookup in choices:
                yield (f"        if ({slot}Saved[uwSlot] && {key}=={line}) {{ {constructor}; "
                       f'{var}={lookup}; if ({var}!=null && {color}!="") {{ ActorSend({var},{color}); }} '
                       f"{slot}[uwSlot]={var}; }}")
        for n,(_,args,call) in enumerate(variants,1):
            condition = slot+"Saved[uwSlot]"
            for kind,name in args:
                if kind=="until":
                    condition+=" && "+name+">GameGetMissionTime()"
            if len(variants)>1:
                condition += f" && uwModel47_kind{variants[0][0]}=={n}"
            if args[0][0]=="visualunit":
                condition += " && "+args[0][1]+"!=null"
            elif len(args)>1 and args[1][0]=="point":
                condition += " && "+args[1][1]+"!=null"
            yield "        if ("+condition+") { "+call+" "+var+"=libNtve_gf_ActorLastCreated(); "+slot+"[uwSlot]="+var+"; }"


def borrowed_actors(actions, declarations):
    """Record which idempotent cosmetic messages were reached for the current unit."""
    if "libNtve_gf_MainActorofUnit" not in actions or "actor" not in declarations:
        return actions, [], []
    vm, _ = _worker_parser()
    prefix="bool Probe(){\n"+declarations+"\n"
    plans=json.loads(vm.get("umsBorrowedActors")(_parser_input(prefix+actions+"\n}")) or "[]")
    offset=prefix.count("\n")+1
    lines=actions.splitlines()
    replay=[]
    for j,item in enumerate(plans):
        name,unit=item["name"],item["unit"]
        if item.get("synthetic"):
            unit=item["unit"]=f"uwHost47_{j}"
            if unit in actions+declarations:
                raise ValueError("reserved actor unit name")
        item["values"]=[]
        mask="uwBorrowed47_"+str(j)
        if mask in actions+declarations:
            raise ValueError("reserved actor mask name")
        item["mask"]=mask
        for _,line in item["origins"]:
            if item.get("synthetic"):
                target=lines[line-offset]
                if target.count("UnitLastCreated()")!=1:
                    raise ValueError("ambiguous actor unit origin")
                lines[line-offset]=f"{unit}=UnitLastCreated();\n"+target.replace("UnitLastCreated()",unit)
            lines[line-offset]+=f"\n{mask}=0;"
        replay.extend([f"{name}=null;",f"if ({unit}!=null && UnitIsValid({unit}) && UnitIsAlive({unit})) {{",
                       f"    {name}=libNtve_gf_MainActorofUnit({unit});"])
        for n,(line,message,*computed) in enumerate(item["messages"]):
            if lines[line-offset].strip()!=message:
                raise ValueError("ambiguous actor message statement")
            if computed:
                field=f"uwMsg47_{j}_{n}"
                if field in actions+declarations:
                    raise ValueError("reserved actor message name")
                item["values"].append(field)
                message=f"ActorSend({name},{field});"
                lines[line-offset]=f"{field}={computed[0]};\n{message}"
            bit=1<<n
            lines[line-offset]+=f"\n{mask}={mask}|{bit};"
            replay.append(f"    if (({mask}&{bit})!=0) {{ {message} }}")
        replay.append("}")
    return "\n".join(lines), plans, replay


def cleanup_factories(files, state):
    """Mark only single-use async argument cells and their proven factories."""
    from bisect import bisect_left
    from ..templates import galaxy
    providers = [(key,code) for key,code in files.items() if "libNtve_gf_CreateModelAtPoint" in code
                 and '"Destroy Immediate"' in code and "TriggerCreate" in code]
    if len(providers)!=1:
        return
    path, source = providers[0]
    if "UMSW47_CleanupOwner" in source:
        return
    include = re.search(r'(?m)^include\s+"TriggerLibs/[^"]+"[ \t]*$',source)
    if not include:
        return
    vm, _ = _worker_parser()
    script = _parser_input(source)
    plans = json.loads(vm.get("umsDelayedCleanup")(script) or "[]")
    if not plans:
        return
    extra=[]
    for i,c in enumerate(script):
        if ord(c)>65535:
            extra.append(i+len(extra)+1)
    edits={}
    for name, origins, read in plans:
        if any(name in content for p,content in files.items() if p!=path):
            continue
        for pos in origins:
            edits[pos]=("libNtve_gf_CreateModelAtPoint","UMSW47_ModelAtPoint")
        edits[read]=(name,"UMSW47_CleanupOwner("+name+")")
        state.rows[:]=[row for row in state.rows if row[0]!=name]
        state.warnings.append(f"TransientArgument\tactor\t{name}\tPrivate cleanup parameter transferred to its invocation")
    if edits:
        for i,(before,after) in sorted(edits.items(),reverse=True):
            offset=i-bisect_left(extra,i)
            if not source.startswith(before,offset):
                raise ValueError("Invalid cleanup constructor range")
            source=source[:offset]+after+source[offset+len(before):]
        files[path]=source[:include.end()]+"\n"+galaxy("WaitVisualFactory")+"\n"+source[include.end():]


def cleanup_model(actions, plans):
    if "UMSW47_CleanupOwner(" not in actions:
        return actions
    from ..frontend.calls import calls
    lines = actions.splitlines()
    for c in calls(actions):
        if c.name!="UMSW47_CleanupOwner":
            continue
        i = actions.count("\n",0,c.start)
        lhs = lines[i].partition("=")[0].strip()
        if not lhs.isidentifier() or lhs in plans:
            raise ValueError("invalid private effect binding")
        prefix="uwVisual47_"+str(i)
        asset,point=prefix+"Asset",prefix+"Point"
        lines[i]+=f"\n{asset}=uw47LastModel;\n{point}=uw47LastPlacement;"
        plans[lhs]=[(i+1,[("string",asset),("point",point)],
                     f"libNtve_gf_CreateModelAtPoint({asset},{point});")]
    return "\n".join(lines)
