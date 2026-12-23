"""Allocate resumable synthetic trigger entries for eligible recursive call edges."""

import re

from ..source import arguments, clean, TYPES
from .frames import MAX_OWNERS


class HelperGraph(dict):
    """Propagate event dependence even through non-suspending helpers."""

    def __init__(self, candidates):
        super().__init__()
        callers = {}
        for fn in candidates:
            for target, _ in fn.calls:
                callers.setdefault(target, set()).add(fn.name)
        def closure(roots):
            pending = list(roots)
            seen = set(pending)
            while pending:
                for caller in callers.get(pending.pop(), ()):
                    if caller not in seen:
                        seen.add(caller)
                        pending.append(caller)
            return seen
        roots = {n for n in callers if n.startswith("Event") or n=="TriggerGetCurrent"}
        self.contextual = closure(roots)
        self.player_only = self.contextual - closure(roots - {"EventPlayer"})
        self.player_helpers = {f.name:(f.kind,f.arguments,f.body) for f in candidates if f.name in self.player_only}


class RecursiveEntries:
    """Reserve entry IDs from the upper end of the actual worker table."""

    def __init__(self, floor, source, cinema, flatten, compile_worker):
        self.floor = floor
        self.source = source
        self.cinema = cinema
        self.flatten = flatten
        self.compile = compile_worker
        self.entries = {}

    def expand(self, body, helpers):
        # Split large inlined call trees at synchronous void edges. The original
        # branch order and typed return expressions stay inside their caller.
        try:
            return self._expand(body,helpers,False)
        except ValueError as exc:
            if "expanded body exceeds" not in str(exc):
                raise
        return self._expand(body,helpers,True)

    def _expand(self, body, helpers, partition):
        contextual = getattr(helpers, "contextual", ())
        # Synthetic triggers have no original event. Carry the proven response
        # through every split edge and inline its non-suspending consumers.
        lifted = getattr(helpers,"player_only", set()) if partition else set()
        contextual = set(contextual) - lifted
        ordinary = helpers
        if lifted:
            helpers = {**helpers.player_helpers, **helpers}
        pending = []
        ids = {name: item[0] for name, item in self.entries.items()}

        def slots(name):
            types=[]
            for spec in arguments(helpers[name][1]):
                param=re.fullmatch(r"(\w+)\s+\w+",spec)
                if not param or param[1] not in TYPES.keys() | {"playergroup"}:
                    raise ValueError("unsupported recursive argument type")
                types.append(param[1])
            return [(kind,f"uwArg{ids[name]}_{i}") for i,kind in enumerate(types)]

        def defer(name,args,destination=None):
            result, params, code = helpers[name]
            if (
                result != ("bool" if destination else "void") or name in contextual
                or name not in lifted and re.search(r"\b(?:Event\w+|TriggerGetCurrent)\s*\(", clean(code))
            ):
                raise ValueError("recursive frame needs a void entry without event reads")
            if name not in ids:
                owner = MAX_OWNERS - len(ids)
                if owner < self.floor:
                    raise ValueError("no free continuation entries")
                ids[name] = owner
                pending.append(name)
            fields=slots(name)
            if len(fields)!=len(args):
                raise ValueError("recursive argument count mismatch")
            # Evaluate arguments before crossing a scheduler boundary. This
            # call has no yield until the child copies each value into locals.
            setup=[f"{var}={expr};" for (_,var),expr in zip(fields,args)]
            owner=ids[name]
            if name in lifted:
                setup.append(f"uwArg{owner}_99=EventPlayer();")
            setup.append(f'if (uwMap[{owner}]==null) {{ uwMap[{owner}]=TriggerCreate("UMSW_Entry{owner}"); }}')
            setup.append(f"TriggerExecute(uwMap[{owner}],false,true);")
            if destination:
                setup.append(f"{destination} = (uwReturnBool[uwSlot]==2);")
            return "\n".join(setup)

        root=None
        def split(name):
            if name==root or name not in ordinary:
                return False
            kind,params,inner=helpers[name]
            if kind not in ("void","bool") or name in contextual or name not in lifted and re.search(r"\b(?:Event\w+|TriggerGetCurrent)\s*\(",clean(inner)):
                return False
            return all(re.fullmatch(r"(\w+)\s+\w+",param) and
                       param.split()[0] in TYPES.keys() | {"playergroup"} for param in arguments(params))
        if partition:
            defer.split=split
        result = self.flatten(body, helpers, defer)
        if not partition and len(result[0])>40000 and result[1]:
            try:
                return self._expand(body,helpers,True)
            except ValueError:
                # The smaller form is optional if the original fits.
                pass
        staged = {}
        while pending:
            name = pending.pop()
            root = name
            owner = ids[name]
            fields=slots(name)
            boolean=helpers[name][0]=="bool"
            entry = (
                ("bool uwReturned47;\n" if boolean else "")
                + "// Actions\nif (!runActions) { return true; }\n"
                + ("uwReturned47 = " if boolean else "") + name
                + "("+",".join(var for _,var in fields)+");\n"
                + ("UMSW_ReturnBool(uwParent,uwReturned47);\n" if boolean else "")
                + "return true;"
            )
            flat, _ = self.flatten(entry, helpers, defer)
            if name in lifted:
                from .entry import event_values
                flat, responses = event_values(flat)
                if responses != [("int","uwEventPlayer","EventPlayer()")]:
                    raise ValueError("unresolved synthetic event context")
                flat="int uwEventPlayer;\n"+flat.replace("// Actions",
                    f"// Variable Initialization\nuwEventPlayer=uwArg{owner}_99;\n// Actions",1)
            worker, n, fields = self.compile(
                f"uwMap[{owner}]", flat, owner, self.source, self.cinema
            )
            if len(worker.encode("utf8")) > 256 * 1024:
                raise ValueError("recursive worker exceeds 256 KiB")
            staged[name] = (owner, name, worker, n, fields, "")
        for name,(owner,target,worker,n,widths,args) in staged.items():
            prologue="".join(f"{kind} {var};\n" for kind,var in slots(name))
            if name in lifted:
                if len(slots(name))>=100:
                    raise ValueError("no event argument slot")
                prologue+=f"int uwArg{owner}_99;\n"
            staged[name]=(owner,target,prologue+worker,n,widths,args)
        self.entries.update(staged)
        return result
