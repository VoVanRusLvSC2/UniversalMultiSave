"""Check each reported dialog relation in the final emitted Galaxy."""
from collections import Counter
import re

from ..presentation import binding_key


def _join(words):
    return re.sub(r"\bumsLocal_(k|i\d+)_*\b", r"\1", "".join(words))


def _verify_key(words, start, key, child, phase):
    """Check the complete cell address, including the order of every axis."""
    axes = re.findall(r"\[(i\d+)\]", child)
    expected = "k=" + key + "".join('+"_"+IntToString(' + axis + ')' for axis in axes) + ";"
    # Include the terminator so an extra column cannot share the same prefix.
    stop = words.index(";", start)
    actual = _join(words[start-2:stop+1])
    if actual != expected:
        raise ValueError(f"Wrong control key for {child} in {phase}")


def _verify_destination(words, ends, call, child):
    """A recreated handle, its liveness gate and the property write must agree."""
    start = call - 1
    while start > 0 and words[start - 1] not in (";", "{", "}"):
        start -= 1
    if _join(words[start:call]) != child + "=":
        raise ValueError(f"Wrong native control destination for {child}")
    start = ends[call + 1] + 1
    if words[start:start + 3] != [";", "if", "("]:
        raise ValueError(f"Missing native property gate for {child}")
    stop = ends[start + 2]
    if _join(words[start + 3:stop]) != child + ">0" or words[stop + 1] != "{":
        raise ValueError(f"Wrong native property gate for {child}")
    payload = _join(words[stop + 2:ends[stop + 1]])
    if payload != f"UMSX_Control(k,{child},false);":
        raise ValueError(f"Wrong native property target for {child}")


def verify_live_owners(stream, ends, rows, *, packed_script=False):
    from ..compiler.cell_ranges import selector, definition
    from ..parser.lexer import tokens
    ranges = {}
    edges = {}
    roots = {}
    for row in rows:
        if row.startswith("WindowRoot49\t"):
            _, _, parent, count = row.split("\t")
            roots[parent] = int(count)
        if row.startswith("WindowEdge49\t"):
            _, _, child, parent, expr = row.split("\t")
            if child in edges or re.sub(r"\[\w+\]", "[]", expr) != re.sub(r"\[\w+\]", "[]", parent):
                raise ValueError(f"Invalid window dependency for {child}")
            edges[child] = (parent, expr)
    if Counter(p for p, _ in edges.values()) != roots:
        raise ValueError("Incomplete dialog graph")
    claims = {}
    raw = {}
    split = {}
    for row in rows:
        if row.startswith("CellRange48\t"):
            _, role, path, low, high, cell = row.split("\t")
            if role!="Control" or not re.fullmatch("c_triggerControlType(Button|Label|CheckBox|Image|ProgressBar)",cell):
                raise ValueError(f"Bad cell type for {path}")
            ranges.setdefault(path, []).append((int(low), int(high), cell))
        if row.startswith("LiveOwnerCheck\t"):
            _, kind, child, parent = row.split("\t")
            key = '"' + binding_key(child, kind) + '"'
            if kind != "Control" or key in claims:
                raise ValueError(f"Bad live UI owner entry {child}")
            claims[key] = (child, parent)
        if row.startswith(("SplitChild48\t", "ProjectedChild48\t")):
            _, kind, child, parent = row.split("\t")
            if kind != "Control" or child in split:
                raise ValueError(f"Bad split child {child}")
            split[child] = parent
        if row.startswith("LiveControl48\t"):
            _, kind, child, parent, native = row.split("\t")
            key = '"' + binding_key(child, kind) + '"'
            fixed = any(r.startswith(f"FixedMeter50\tControl\t{child}\t") for r in rows)
            meter = (native=="c_triggerControlTypeProgressBar"
                     and (fixed or (child.endswith("[i0]") and parent.endswith("[i0]")))
                     and any(r.startswith(f"GraphControl49\tControl\t{child}\t{parent}\tProgressBar\t") for r in rows))
            # Scalar bars use the split builder's range codec. The registered
            # verifier below checks the owner, writes and both Built calls.
            if native=="c_triggerControlTypeProgressBar" and "[" not in child and "[" not in parent:
                route = f"BuilderControl49\tControl\t{child}\t{parent}\t{native}\tRaw48\t"
                meter = sum(r.startswith(route) for r in rows)==1
            if kind != "Control" or key in raw or not (meter or re.fullmatch("c_triggerControlType(Button|Label|CheckBox|Image)", native) or (child in ranges and native==selector(child)+"(i0)")):
                raise ValueError(f"Bad native control entry {child}")
            raw[key] = child, parent, native
    ordered = [row.split("\t") for row in rows if row.startswith("ProjectedSlots49\t")]
    if ordered:
        _verify_projected_slots(stream, ends, ordered, split)
    from .dialog_roots import verify as verify_roots
    proven = verify_roots([t.text for t in stream],rows)
    guarded={}
    partial={row.split("\t")[2] for row in rows if row.startswith("Partial\tControl\t")}
    for row in rows:
        if row.startswith("CursorGuard49\t"):
            _,kind,child,parent=row.split("\t")
            if kind!="Control" or child in guarded or (child not in partial and child not in proven) or split.get(child)!=parent:
                raise ValueError(f"Unverified dialog cursor for {child}")
            guarded[child]=parent
    for key, (child, parent, _) in raw.items():
        if claims.get(key) != (child, parent):
            raise ValueError(f"Unmatched native control {child}")
    for child, (_, expr) in edges.items():
        key = '"' + binding_key(child, "Control") + '"'
        if key not in raw or raw[key][1] != expr or child in split:
            raise ValueError(f"Wrong graph owner for {child}")
    if ranges:
        words = [token.text for token in stream]
        for path, parts in ranges.items():
            pos = 0
            for low, high, _ in parts:
                if low != pos or high < low:
                    raise ValueError(f"Invalid cell intervals for {path}")
                pos = high+1
            if raw.get('"'+binding_key(path,"Control")+'"', (None,))[-1]!=selector(path)+"(i0)":
                raise ValueError(f"Missing mixed control route for {path}")
            recipe = [t.text for t in tokens(definition(path,parts))]
            if sum(words[i:i+len(recipe)]==recipe for i,t in enumerate(words) if t=="int")!=1:
                raise ValueError(f"Changed cell selector for {path}")
    factories = {}
    for child, parent in split.items():
        key = '"' + binding_key(child, "Control") + '"'
        if key not in raw or claims.get(key) != (child, parent):
            raise ValueError(f"Missing native route for split child {child}")
        factories.setdefault("UMSX_UI" + binding_key(parent, "Dialog"), []).append(child)
    from .registered_controls import verify as verify_registered
    verify_registered(stream, ends, rows)
    eager = {r.split("\t")[2] for r in rows if r.startswith("FixedBuilder50\t")}
    startup = any(r.startswith("FixedWindow49\t") for r in rows)
    if roots or eager or startup or any(r.startswith(('PrivateWindow49\t','ArtWindow49\t')) for r in rows):
        words = [token.text for token in stream]
        # A correctly routed call is insufficient when the packed helper
        # itself lost a property read or stopped returning the failure.
        from ..parser.lexer import tokens as lex, pairs
        from ..templates import galaxy
        check = "UMSF49_VerifyWindow"
        template = list(lex(galaxy("WindowGraph49")))
        definition = next(i for i,t in enumerate(template) if t.text==check)
        bounds = pairs(template)
        last = bounds[bounds[definition+1]+1]
        expected = [t.text for t in template[definition-1:last+1]]
        actual = [words[i-1:ends[ends[i+1]+1]+1] for i,word in enumerate(words)
                  if word==check and words[i+1:i+2]==["("] and words[ends[i+1]+1]=="{"]
        if actual != [expected]:
            raise ValueError("Changed window property readback")
    if not claims and not eager and not startup:
        return 0
    phases = {"UMS_AutoCheckFields": "true", "UMS_AutoSave": "true", "UMS_AutoPrepareFields": "false"}
    seen = Counter()
    operations = {"UMS_AutoCheckFields": ["CheckRaw"], "UMS_AutoSave": ["SaveRaw"],
                  "UMS_AutoPrepareFields": ["CheckRaw", "PrepareRaw"]}
    order = {}
    calls = Counter()
    words = [token.text for token in stream]
    from .cursor_owner import verify as verify_cursor
    verify_cursor(words, ends, rows, guarded)
    # The interleaved allocation pass has its own exact token contract.
    # Require the ordinary per-field property pass separately, exactly once.
    from .branch_order import verify_runs
    repairs = verify_runs(words, ends, rows, [r.split("\t") for r in rows if r.startswith("BuilderControl49\t")])
    from .decorations import verify as verify_decorations
    verify_decorations(words, ends, rows, raw, split)
    from .displaced import verify_displaced
    verify_displaced(words, ends, rows, raw)
    # World-restored verification must address the same indexed dialog
    # as the factory. A probe on a sibling slot is not evidence.
    from .fixed_windows import verify as verify_fixed
    verify_fixed(words,ends,rows,roots,packed_script=packed_script)
    pending = set(roots) | eager
    for i, fn in enumerate(words):
        if fn != "UMS_AutoRestore" or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1]+1
        if words[brace] != "{":
            continue
        key_index = None
        for j in range(brace+1, ends[brace]):
            if words[j].startswith('"A') and words[j-1] == "=":
                key_index = j
            if words[j] != "UMSF49_VerifyWindow":
                continue
            parent = _join(words[j+4:ends[j+1]])
            if parent not in pending or key_index is None or words[key_index] != '"'+binding_key(parent, "Dialog")+'"':
                raise ValueError("Wrong window readback handle")
            _verify_key(words, key_index, words[key_index], parent, fn)
            start = words.index(";", key_index)+1
            if _join(words[start:ends[j+1]+6]) != f"if(!UMSF49_VerifyWindow(k,{parent})){{return;}}":
                raise ValueError("Window mismatch must interrupt restore")
            pending.remove(parent)
    if pending:
        raise ValueError("Missing window readback")
    ready = set()
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1]+1
        if words[brace] != "{":
            continue
        key = None
        for j in range(brace+1, ends[brace]):
            if j in repairs:
                continue
            if words[j].startswith('"A') and words[j-1] == "=":
                key = words[j]
                key_index = j
                if key in claims:
                    _verify_key(words, j, key, claims[key][0], fn)
            if fn == "UMS_AutoPrepareFields" and words[j] == "UMSF49_ResolveWindow":
                parent = _join(words[j+4:ends[j+1]])
                if parent not in roots or key != '"'+binding_key(parent, "Dialog")+'"' or parent in ready:
                    raise ValueError("Wrong graph factory")
                _verify_key(words, key_index, key, parent, fn)
                start = words.index(";", key_index) + 1
                expected = f'if({parent}<=0&&UMS_LoadBool(k+"Live")){{{parent}=UMSF49_ResolveWindow(k,{parent});}}'
                if _join(words[start:ends[j+1]+3]) != expected:
                    raise ValueError(f"Wrong graph allocation guard or destination for {parent}")
                ready.add(parent)
            if fn == "UMS_AutoPrepareFields" and words[j] in factories:
                if words[j+1:j+4] != ["(", ")", ";"]:
                    raise ValueError("Invalid split window builder call")
                calls.update(factories[words[j]])
            if words[j] in {"UMSF48_CheckRaw", "UMSF48_SaveRaw", "UMSF48_PrepareRaw"}:
                if key not in raw or words[j+1] != "(":
                    raise ValueError(f"Unreported native control in {fn}")
                child, parent, native = raw[key]
                op = words[j].removeprefix("UMSF48_")
                suffix = ""
                if op == "CheckRaw":
                    owner_key = binding_key(parent, "Dialog") if phases[fn] == "true" and split.get(child) == parent else ""
                    suffix = f',{phases[fn]},"{owner_key}"'
                    if child in edges and phases[fn] == "true":
                        root, expr = edges[child]
                        ref = '"' + binding_key(root,"Dialog") + '"'
                        ref += "".join('+"_"+IntToString(' + axis + ')' for axis in re.findall(r"\[(\w+)\]",expr))
                        suffix = ",true," + ref
                args = _join(words[j+2:ends[j+1]])
                if args != f"k,{child},{parent},{native}{suffix}" or seen[fn,key] != 1:
                    raise ValueError(f"Wrong native control check for {child} in {fn}")
                if op == "PrepareRaw":
                    if child in edges and edges[child][0] not in ready:
                        raise ValueError(f"Missing or late graph parent for {child}")
                    if child in split and calls[child] != 1:
                        raise ValueError(f"Missing or late split window builder for {child}")
                    _verify_destination(words, ends, j, child)
                order.setdefault((fn,key), []).append(op)
            if words[j] != "UMSF48_LiveOwner":
                continue
            if key not in claims or words[j+1] != "(":
                raise ValueError(f"Unreported live UI check in {fn}")
            child, parent = claims[key]
            args = _join(words[j+2:ends[j+1]])
            if args != f"k,{child},{parent},{phases[fn]}":
                raise ValueError(f"Wrong live UI check for {child} in {fn}")
            seen[fn, key] += 1
    for fn in phases:
        for key, (child, _) in claims.items():
            if key in raw and order.get((fn, key)) != operations[fn]:
                raise ValueError(f"Missing or reordered native control operations for {child} in {fn}")
            if seen[fn, key] != 1:
                raise ValueError(f"Missing or duplicate live UI check for {child} in {fn}")
    if ready != roots.keys():
        raise ValueError("Missing window graph factory")
    if any(calls[child] != 1 for child in split):
        raise ValueError("Repeated split window builder")
    return len(claims)


def _verify_projected_slots(stream, ends, entries, split):
    """Match literal handoffs in the generated builder, never in the map body."""
    words = [token.text for token in stream]
    bodies = {}
    for i, word in enumerate(words[:-4]):
        if word=="void" and words[i+1].startswith("UMSX_UI") and words[i+2:i+5]==["(",")","{"]:
            bodies.setdefault(words[i+1], []).append("".join(words[i+5:ends[i+4]]))
    for _, kind, child, parent, cells in entries:
        name = "UMSX_UI"+binding_key(parent, "Dialog")
        if kind!="Control" or split.get(child)!=parent or len(bodies.get(name, ()))!=1 or not child.endswith("[i0]"):
            raise ValueError(f"Missing projected family {child}")
        pattern = r"(?<![.\w])"+re.escape(child[:-4])+r"\[([0-9]+)\]=DialogControlLastCreated\(\);"
        expected = cells.split(",")
        if len(set(expected))!=len(expected) or re.findall(pattern,bodies[name][0])!=expected:
            raise ValueError(f"Changed projection order for {child}")
