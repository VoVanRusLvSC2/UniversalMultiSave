"""Give unnamed NativeLib controls durable slots in an editable include."""
from collections import Counter, defaultdict
from hashlib import sha256

from ..presentation import binding_key


def plan_anonymous(facts, recipes, state, source, sources):
    """Only instrument complete families with a unique, replayable owner."""
    edits = defaultdict(str)
    covered = set()
    plans = facts.get("anonymousPlans", ())
    counts = Counter(plan[0] for plan in plans)
    for owner, index, decl, size, sites, transfers, private in plans:
        if counts[owner] != 1 or owner not in recipes or recipes[owner][0]:
            continue
        # No unexamined include may write the parameter mailbox or invoke
        # the worker with a numeric argument from another control family.
        if any(name in text for text in sources if text is not source for name in private):
            continue
        if any(parent == owner for parent, _ in recipes.values()):
            continue
        if not 0 < decl <= len(source) or source[decl-1] != ";":
            raise ValueError(f"Bad dialog declaration span for {owner}")
        # Offsets and comments are deliberately absent from the bank identity.
        stem = "gv_umsAnon48_" + sha256(owner.encode()).hexdigest()[:16] + "_"
        if any(stem in text for text in sources):
            continue
        for ordinal, (creator, args, start, end, stop, mode, *proof) in enumerate(sites):
            if not (decl <= start < end < stop <= len(source) and source.startswith(creator, start)
                    and source[end-1] == ")" and source[stop-1] == ";"):
                raise ValueError(f"Bad anonymous control span for {owner}")
            name = stem + str(ordinal)
            field = name + "[]"
            target = f"{name}[{index}]"
            key = binding_key(name + "[i0]", "Control")
            edits[decl] += f" int[{size}] {name};"
            edits[start] += target + "=UMSL47_RegisterControl("
            edits[end] += ")"
            edits[stop] += f' UMSL47_Claim("{key}_"+IntToString({index}),true,{target});'
            state.observed_widgets[field] = "Control"
            state.anonymous_widgets[field] = (owner, creator, source.count("\n", 0, start)+1)
            recipes[field] = (owner, (creator, tuple(args), stop))
            if mode:
                state.private_images[name+"[i0]"] = mode
                # This handle is generated after the initial AST inventory.
                # The anonymous pass proves all cursor uses up to replacement.
                if creator == "libNtve_gf_CreateDialogItemImage" and mode in {"fixed", "fade"}:
                    effects = ["DialogControlFadeTransparency"] if mode == "fade" else []
                    state.registered_effects[field] = ("c_triggerControlTypeImage", effects, [])
            elif proof and isinstance(proof[0], list):
                kind = creator.removeprefix("libNtve_gf_CreateDialogItem")
                if kind in {"Label", "Image"}:
                    state.registered_effects[field] = ("c_triggerControlType"+kind, proof[0], proof[0])
        for callback, local in transfers:
            state.control_locals.setdefault(callback, set()).add(local)
        covered.add(owner)
    return edits, covered
