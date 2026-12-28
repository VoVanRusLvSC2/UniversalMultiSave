"""Verify the exact XML roster in packed Galaxy, including empty array cells."""
from .packed_tokens import PackedTokens, matching_positions
import re
from collections import Counter, defaultdict

from ..compiler.stock_slots import StockSlots
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def _plans(rows):
    counts = Counter(rows)
    claims = Counter()
    plans = {}
    bindings = defaultdict(list)
    for row in rows:
        if row.startswith("Supported\tControl\t") and "\tStartup layout array." in row:
            claims[row.split("\t")[2]] += 1
        if row.startswith("LayoutBinding\t"):
            _, kind, field, rule = row.split("\t", 3)
            bindings[field].append((kind, rule))

    for row in rows:
        if not row.startswith("LayoutSlots50\t"):
            continue
        _, role, field, size, kind, measured, callback, handle = row.split("\t")
        entry = f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit."
        if (role != "Control" or field in plans or not field.endswith("[i0]") or measured not in ("0", "1")
                or kind not in {"c_triggerControlTypePanel", "c_triggerControlTypeButton"}
                or sum(line.startswith(entry) for line in rows) != 1
                or counts[f"StockPosition\tControl\t{field}"] != 1):
            raise ValueError(f"Unverified startup roster for {field}")
        cells = {}
        for actual, rule in bindings[field]:
            m = re.fullmatch(r'i0==(0|[1-9]\d*) ("[a-zA-Z0-9_/$.:@ -]+")', rule)
            if (not m or actual != kind or int(m[1]) >= int(size) or int(m[1]) in cells
                    or m[2].lower() in (p.lower() for p in cells.values())):
                raise ValueError(f"Invalid XML binding for {field}: {rule}")
            cells[int(m[1])] = m[2]
        if len(cells) < 2:
            raise ValueError(f"Incomplete XML bindings for {field}")
        plans[field] = StockSlots(int(size), kind, measured == "1", tuple(sorted(cells.items())))
    if claims != Counter(plans.keys()):
        raise ValueError("Missing or duplicate startup layout array")
    return plans


def _parts(rows, slots):
    from ..compiler.stock_parts import StockPart

    claims = Counter(line.split("\t")[2] for line in rows if line.startswith("Supported\tControl\t")
                     and "\tStartup panel child." in line)
    panels = {line.split("\t")[2] for line in rows if line.startswith("StartupPosition48\tControl\t")}
    parts = []
    for line in rows:
        if not line.startswith("StockPart50\t"):
            continue
        _, role, name, host, kind, anchor, offset, width, lo, hi = line.split("\t")
        part = StockPart(name, host, kind, anchor, int(offset), int(width), int(lo), int(hi))
        if (role != "Control" or host not in panels or anchor not in slots or claims[name] != 1
                or kind not in {"c_triggerControlTypeImage", "c_triggerControlTypeLabel"}
                or not 0 <= part.width <= 512 or name.endswith("[i0]") != bool(part.width)
                or not 0 <= part.low < part.high <= (part.width or 1)
                or not set(range(part.low + part.offset, part.high + part.offset)) <= dict(slots[anchor].cells).keys()):
            raise ValueError(f"Unverified stock panel attachment {name}")
        del claims[name]
        parts.append(part)
    if claims:
        raise ValueError("Missing stock panel attachments")
    return parts


def _verify_parts(parts, bodies, require):
    require(galaxy("StockPart50"), "UMSF50_StockPart", journal=True)
    require(galaxy("GraphControl49"), "UMSF50_SeatProperties", journal=True)
    for part in parts:
        field = part.path
        key = binding_key(field, "Control")
        require(part.guard(True), "UMSF50_StockPart", bodies["UMS_AutoCheckFields"])
        require(part.guard(False), "UMSF50_StockPart", bodies["UMSX_Prepare"])
        for method, save in (("UMS_AutoSave", "true"), ("UMS_AutoPrepareFields", "false")):
            before, after = f'k="{key}";', ''
            if part.width:
                before = f'i0=0; while(i0<{part.width}) {{ k="{key}"+"_"+IntToString(i0);'
                after = 'i0+=1; }'
            require(before + f' if ({field}>0) {{ UMSX_Control(k,{field},{save}); }}' + after,
                    f'"{key}"', bodies[method])


def verify_stock_slots(stream, ends, rows):
    from . import panel_surfaces, native_panels
    native = native_panels.plans(rows)
    remaining = int(bool(native)) + 3*len(native)
    surfaces = panel_surfaces.plans(rows)
    plans = _plans(rows)
    parts = _parts(rows, plans)
    expected_parts = int(bool(parts)) + sum(4 if p.width else 2 for p in parts)
    positions = defaultdict(list)
    counts = stream.counts if isinstance(stream, PackedTokens) else Counter(t.text for t in stream)
    remaining -= counts.get("UMSF50_NativePanel",0)
    checks = counts.get("UMSF50_PanelSurface",0)
    expected_parts -= counts.get("UMSF50_StockPart",0)
    for i in matching_positions(stream, "UMSF50_LayoutA"):
        positions[stream[i].text].append(i)
    if expected_parts:
        raise ValueError("Missing or repeated stock attachment checks")
    if {plan.symbol(f): 4 for f, plan in plans.items()} != {k: len(v) for k, v in positions.items()}:
        raise ValueError("Missing or duplicate stock slot check")
    if checks != int(bool(surfaces)) + 3*len(surfaces):
        raise ValueError("Missing or duplicate panel surface check")
    if remaining:
        raise ValueError("Missing or duplicate native panel check")
    if not plans and not surfaces and not native:
        return
    local = re.compile(r"^umsLocal_(k|i0|p|mask)_*$")
    words = [local.sub(r"\1", t.text) if t.text.startswith("umsLocal_") else t.text for t in stream]
    phases = ("UMS_AutoSave", "UMS_AutoCheckFields", "UMSX_Prepare", "UMS_AutoPrepareFields")
    bodies = {}
    for i, word in enumerate(words):
        if word in phases and words[i+1] == "(":
            brace = ends[i+1] + 1
            if words[brace] == "{":
                if word in bodies:
                    raise ValueError(f"Duplicate {word} dispatcher")
                bodies[word] = brace, ends[brace]
    if set(bodies) != set(phases):
        raise ValueError("Missing layout array dispatcher")

    def require(source, anchor, region=(0, len(words)), *, journal=False):
        lo, hi = region
        starts = positions.get(anchor)
        if starts is None:
            starts = [i for i in range(lo, hi) if words[i] == anchor]
        # The map instrumenter indexes computed DataTable names. Accept
        # only its exact emitted variant or the original verification unit.
        variants = {source, index_table_names(source)} if journal else {source}
        matches = 0
        for variant in variants:
            expected = [t.text for t in tokens(variant)]
            offset = expected.index(anchor)
            matches += sum(lo <= i-offset and i-offset+len(expected) <= hi and
                           words[i-offset:i-offset+len(expected)] == expected for i in starts)
        if matches != 1:
            raise ValueError(f"Missing or altered stock slot validation in {anchor}")

    if native:
        native_panels.verify(native, words, bodies, require)
    if surfaces:
        panel_surfaces.verify(surfaces, words, bodies, require)
    if parts:
        _verify_parts(parts, bodies, require)
    require(galaxy("StartupPosition48"), "UMSF49_StockState", journal=True)
    for field, plan in plans.items():
        name = plan.symbol(field)
        key = binding_key(field, "Control")
        require(plan.render(field), name)
        require(f'i0=0; while(i0<{plan.width}) {{ k="{key}"+"_"+IntToString(i0); '
                f'if (!{name}(k,{field},i0,0)) {{ return; }} UMS_SaveBool(k+"Live",{field}>0); '
                f'if ({field}>0) {{ UMSX_StockPosition47({field}); }} '
                f'if ({field}>0) {{ UMSX_Control(k,{field},true); }} i0+=1; }}',
                name, bodies[phases[0]])
        for phase in (1, 2):
            require(plan.guard(field, phase), name, bodies[phases[phase]])
        lo, hi = bodies[phases[2]]
        if not (words.index("UMSX_EndLayout", lo, hi) < next(i for i in positions[name] if lo < i < hi)):
            raise ValueError(f"Premature layout readback for {field}")

        # Restrict the XML lookup tests to the preparation loop for this key.
        lo, hi = bodies[phases[3]]
        start = words.index(f'"{key}"', lo, hi)
        left = next(j for j in range(start, lo, -1) if words[j] == "{")
        region = left, ends[left]
        if region[1] > hi:
            raise ValueError(f"Unbounded stock slot preparation for {field}")
        require(f'i0=0; while(i0<{plan.width}) {{ k="{key}"+"_"+IntToString(i0); '
                'if (UMS_LoadBool(k+"Live")) {', f'"{key}"', (lo, hi))
        for slot, path in plan.cells:
            require(f'if (i0=={slot}) {{ if ({field}<=0 || !DataTableValueExists(true,"UMS.xml."+IntToString({field})) '
                    f'|| DataTableGetString(true,"UMS.xml."+IntToString({field}))!={path}) {{ '
                    f'{field}=UMSX_DialogControlHookupStandard({plan.kind},{path}); }} }}',
                    "UMSX_DialogControlHookupStandard", region)
        require(f'if ({field}>0) {{ UMSX_Control(k,{field},false); }} }} }} else {{ '
                f'{field}=c_invalidDialogControlId; }} i0+=1;', "UMSX_Control", region)
