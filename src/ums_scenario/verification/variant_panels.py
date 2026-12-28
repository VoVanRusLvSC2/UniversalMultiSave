"""Check both sides of image selection in packed checkpoint workers."""
from hashlib import sha256
from ..compiler.registered_ui import variant_guard
from ..parser.lexer import tokens
from ..presentation import binding_key


def verify(stream, ends, rows):
    entries = [r.split("\t")[1:] for r in rows if r.startswith("VariantPanel50\t")]
    if not entries:
        return
    from .widget_factory import _wait_bodies
    functions = {t.text for t in stream if t.text.startswith("UMSW_Run")}
    bodies = _wait_bodies(stream,ends,functions | {"UMS_AutoCheckFields"})
    seen = set()
    for owner, callback, flag, csv in entries:
        suffix = sha256(owner.encode()).hexdigest()[:16]
        children = csv.split(",")
        if (owner in seen or flag!="lv_umsVariant50_"+suffix or not 2<=len(children)<=32 or
                children!=[f"gv_umsVariant50_{suffix}_{i}" for i in range(len(children))]):
            raise ValueError(f"Incorrect image alternatives for {owner}")
        seen.add(owner)
        guard = "".join(t.text for t in tokens(variant_guard(children)))
        if bodies.get("UMS_AutoCheckFields","").count(guard)!=1:
            raise ValueError(f"Missing image exclusivity check for {owner}")
        workers = [body for name,body in bodies.items() if name in functions and flag in body]
        if len(workers)!=1:
            raise ValueError(f"Ambiguous variant continuation for {callback}")
        worker = workers[0]
        if (worker.count("bool"+flag+";")!=1 or worker.count(flag+"=true;")!=1 or
                not 0<=worker.find("uwPc=uwStep[uwSlot];")<worker.find(flag+"=true;")<worker.find("UMSW_Sleep(")
                or "uwPanel47Phase" in worker):
            raise ValueError(f"Invalid restored variant cursor for {owner}")
        for child in children:
            key = binding_key(child,"Control")
            stamp = f'{child}=UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())'
            guard = f'UMSL48_OwnsChild("{key}",{child},{owner})'
            if (worker.count(stamp)!=1 or guard not in worker or "DialogControlSetSize("+child+"," not in worker
                    or f"WidgetPreflight\tControl\t{child}\t{owner}" not in rows):
                raise ValueError(f"Unverified variant image {child}")
