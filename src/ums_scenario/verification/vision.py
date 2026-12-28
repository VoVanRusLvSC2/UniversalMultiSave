"""Check the packed vision transaction and its entry points before shipping."""
from ..parser.lexer import tokens
from ..templates import galaxy
from ..analysis.vision_release import needs_witness, release_worker, hook_release
from .archive_scripts import component_tokens


def _compact(source):
    return " ".join(t.text for t in tokens(source))


def _verify_grids(stages, rows, stream):
    """Match the ordered registry to actual field transfers in the packed script."""
    import re
    from ..analysis.vision_grids import readback
    from ..analysis.vision_registry import _fields, _preflight

    entries = []
    strict = set()
    recipes = {}
    for line in rows:
        if line.startswith("VisionEntire50\t"):
            _, name = line.split("\t")
            if name in recipes:
                raise ValueError("Duplicate whole-map vision proof")
            recipes[name] = 1
        if line.startswith("VisionEmpty50\t"):
            _, name = line.split("\t")
            if name in recipes:
                raise ValueError("Duplicate empty vision proof")
            recipes[name] = 0
        if line.startswith("VisionRetired50\t"):
            _, name, value = line.split("\t")
            ids = value.split(",")
            if name in recipes or len(ids)>32 or any(not v.isdecimal() or int(v)<4 for v in ids):
                raise ValueError("Invalid fixed vision recipe")
            options = tuple(map(int, ids))
            if tuple(sorted(set(options))) != options or ",".join(map(str,options))!=value:
                raise ValueError("Noncanonical fixed vision recipe set")
            recipes[name] = options[0] if len(options)==1 else options
        if not line.startswith("VisionGrid50\t"):
            continue
        _, path, ordinal, layout, sites = line.split("\t")
        widths = [] if layout=="-" else layout.split(",")
        if (ordinal!=str(len(entries)) or not sites.isdecimal() or
                not all(n.isdecimal() and int(n)>0 for n in widths) or
                re.findall(r"\[(\w+)\]", path)!=[f"i{i}" for i in range(len(widths))]):
            raise ValueError(f"Invalid vision grid {path}")
        axes = tuple((f"i{i}", int(n)) for i,n in enumerate(widths))
        entries.append((path, axes, int(sites)))
        if int(sites):
            strict.add(path)
    supported = {row.split("\t")[2] for row in rows
                 if row.startswith("Supported\trevealer\t") and ("\tNamed region source." in row or "\tFixed region source." in row)}
    fixed = {row.split("\t")[2] for row in rows
             if row.startswith("Supported\trevealer\t") and "\tFixed region source." in row}
    empty = {row.split("\t")[2] for row in rows
             if row.startswith("Supported\trevealer\t") and "\tVerified empty vision field." in row}
    entire = {row.split("\t")[2] for row in rows
              if row.startswith("Supported\trevealer\t") and "\tWhole-map region source." in row}
    if entire != {name for name,value in recipes.items() if value==1}:
        raise ValueError("Missing whole-map vision proof")
    supported.update(entire)
    # The earlier whole-program pass may already mark a declaration unused.
    # Keep that classification, while still checking the emitted zero codec.
    empty.update(row.split("\t")[2] for row in rows
                 if row.startswith("Unused\trevealer\t") and "\tAST declaration only," in row
                 and recipes.get(row.split("\t")[2])==0)
    if (empty!={name for name,value in recipes.items() if not value}
            or not empty.issubset({name for name,_,sites in entries if not sites})
            or fixed!={name for name,value in recipes.items() if needs_witness(value)} or strict != supported):
        raise ValueError("Missing or duplicate placed vision proof")
    if fixed:
        packed = " ".join(t.text for t in stream)
        helper = galaxy("VisionOwners")
        cleanup = hook_release(helper[helper.index("void UMSR47_VisRevealerDestroy("):])
        if (packed.count(_compact(release_worker(entries, recipes)))!=1 or
                packed.count(_compact(cleanup))!=1 or packed.count(" UMSR50_RememberRelease (")!=3):
            raise ValueError("Invalid vision retirement witness")
    save = stages["UMSR47_SaveVision"]
    if not entries:
        if '"SightRef0_"' in save:
            raise ValueError("Missing vision grid inventory")
        return
    fields = [(name,"revealer",axes) for name,axes,_ in entries]
    if (len(set(item[0] for item in entries))!=len(entries)
            or not save.endswith(_compact(_fields(fields,True,strict,recipes)))
            or stages["UMSR47_ValidateVision"].count(_compact(_preflight(fields,strict,recipes)))!=1
            or stages["UMSR47_LoadVision"].count(_compact(_fields(fields,False,recipes=recipes)+"\n"+readback(entries,recipes)))!=1):
        raise ValueError("Altered sparse vision bindings or readback")


def verify(stream, ends, rows):
    proofs = sum(row.startswith("VisionPreflight50\t") for row in rows)
    names = {"UMS_AutoCheckFields", "UMS_AutoCapture", "UMS_AutoApply",
             "UMSR47_SaveVision", "UMSR47_LoadVision", "UMSR47_ValidateVision", "UMSR47_AbortVision"}
    stages = {}
    for i, t in enumerate(stream[:-2]):
        if t.text not in names or stream[i+1].text!="(":
            continue
        brace = ends[i+1]+1
        if stream[brace].text!="{":
            continue
        if t.text in stages:
            raise ValueError("Duplicate vision phase "+t.text)
        stages[t.text] = " ".join(x.text for x in stream[brace+1:ends[brace]])
    if not proofs and "UMSR47_ValidateVision" not in stages:
        return 0
    if proofs!=1 or stages.keys()!=names:
        raise ValueError("Incomplete vision transaction")
    gate = 'if(!UMSR47_ValidateVision()){DataTableSetString(true,"UMS.Block","Invalid vision snapshot");return false;}'
    def exactly_once(phase, call):
        return (" "+stages[phase]+" ").count(" "+_compact(call)+" ")==1

    if (not exactly_once("UMS_AutoCheckFields",gate) or
            not exactly_once("UMS_AutoCapture","UMSR47_SaveVision();") or
            not exactly_once("UMS_AutoApply","UMSR47_LoadVision();")):
        raise ValueError("Unbound vision transaction")

    if (sum(row.startswith("VisionCursor50\t") for row in rows)!=1 or
            not exactly_once("UMSR47_SaveVision",'UMS_SaveInt("SightCursor50",UMSR47_Find(UMSR47_VisRevealerLastCreated())+1);') or
            not exactly_once("UMSR47_ValidateVision",'int cursor=UMS_LoadInt("SightCursor50")-1;')):
        raise ValueError("Incomplete vision cursor capture")
    _verify_grids(stages, rows, stream)
    source = galaxy("VisionState")
    capture = source.split('    if (umsr47Lost)',1)[1].split('@saveFields',1)[0]
    if stages["UMSR47_SaveVision"].count(_compact('if (umsr47Lost)' + capture)) != 1:
        raise ValueError("Unverified vision records or region links")
    validate = stages["UMSR47_ValidateVision"]
    load = stages["UMSR47_LoadVision"]
    timed = sum(row.startswith("VisionDuration50\t") for row in rows)
    if timed or "UMSR50_CheckDurations" in validate.split():
        validation = 'if (!UMSR50_CheckDurations(total)) { DataTableSetString(true,"UMS.Block","Invalid vision deadlines"); return false; }'
        if (timed!=1 or not exactly_once("UMS_AutoCapture","UMSR47_SaveVision();UMSR50_SaveDurations();") or
                not exactly_once("UMSR47_ValidateVision", validation) or
                not exactly_once("UMSR47_LoadVision","UMSR50_LoadDurations();") or
                load.index("UMSR50_LoadDurations") < load.index("UMSR47_RestoreCursor")):
            raise ValueError("Incomplete timed vision transaction")
    table = "UMSR47_CheckSightTable" in validate.split()
    if table:
        if (not exactly_once("UMS_AutoCapture","UMSR47_SaveTableSight();") or
                not exactly_once("UMSR47_ValidateVision","if(!UMSR47_CheckSightTable(total)){return false;}") or
                not exactly_once("UMS_AutoApply","UMSR47_LoadVision();UMSR47_LoadTableSight();")):
            raise ValueError("Unbound shared vision table")
    # Include allocation, abort and commit as one contiguous sequence. A
    # constructor failure must not run a single destructive commit operation.
    transaction = source.split("@tableStart",1)[1].split("@loadFields",1)[0]
    transaction = transaction.replace("@clearTable","UMSR47_ClearTableSight();" if table else "")
    abort = source.split("void UMSR47_AbortVision(int i,string reason) {",1)[1].split("\n}",1)[0]
    checks = source.split("@preflight",1)[1].split("@checkTable",1)[0]
    if (load.count(_compact(transaction))!=1 or stages["UMSR47_AbortVision"]!=_compact(abort)
            or validate.count(_compact(checks))!=1):
        raise ValueError("Altered vision validation, allocation or cleanup")
    return 1

def verify_cursor(sources, durations=None):
    """The owner registry may be in an editable include, separate from IO."""
    template = galaxy("VisionOwners")
    start = template.index("int[4097] umsr47Previous;")
    end = template.index("void UMSR47_VisRevealerEnable(", start)
    # Library adoption is inserted just before Enable. Search the complete
    # cursor and allocator block independently of any such insertion.
    expected = _compact(template[start:end])
    cleanup = template[template.index("void UMSR47_VisRevealerDestroy("):]
    owners = releases = native_reads = deadlines = 0
    for source in sources:
        if "VisRevealerLastCreated" not in source and "UMSR47_VisRevealerDestroy" not in source:
            continue
        text = " ".join(t.text for t in component_tokens(sources, source))
        if "UMSR50_SaveDurations" in source:
            deadlines += text.count(_compact(galaxy("VisionDuration50")))
        owners += text.count(expected)
        releases += text.count(_compact(hook_release(cleanup) if "UMSR50_RememberRelease" in source else cleanup))
        native_reads += (" "+text).count(" VisRevealerLastCreated (")
    if (owners, releases, native_reads)!=(1, 1, 2):
        raise ValueError("Untracked vision cursor or altered registry helper")
    if durations is not None and deadlines!=durations:
        raise ValueError("Altered timed vision scheduler")
    return owners


def duration_routes(sources, declared):
    """Count actual area actions after assembly, excluding private fallbacks.

    A source script can keep native actions next to managed ones. Never
    count a cliff-sensitive action or the scheduler's own fallback as covered.
    """
    from ..parser.lexer import pairs

    managed = native = cliffs = 0
    wrappers = {"UMSR50_Reveal", "UMSR50_RevealPlayable"}
    for source in sources:
        if "VisRevealArea" not in source and "UMSR50_Reveal" not in source:
            continue
        stream = component_tokens(sources, source)
        links = pairs(stream)
        end = -1
        for i, t in enumerate(stream[:-1]):
            if i < end or stream[i+1].text != "(":
                continue
            if t.text not in wrappers and t.text != "VisRevealArea":
                continue
            close = links[i+1]
            if i and stream[i-1].text == "void":
                # verify_cursor checks both helper bodies against the template.
                if t.text in wrappers and stream[close+1].text == "{":
                    end = links[close+1]
                continue
            if t.text == "VisRevealArea":
                native += 1
                if stream[close-1].text == "true":
                    cliffs += 1
                continue
            commas = []
            j = i+2
            while j < close:
                if stream[j].text == ",":
                    commas.append(j)
                j = links[j]+1 if stream[j].text in ("(", "[", "{") else j+1
            if len(commas)!=3 or commas[-1]!=close-2 or stream[close-1].text!="false":
                raise ValueError(f"Unverified area reveal at line {t.line}")
            managed += 1
    if bool(managed)!=bool(declared):
        raise ValueError("Area reveal calls disagree with the duration registry")
    return {"managed":managed, "native":native, "cliffs":cliffs}
