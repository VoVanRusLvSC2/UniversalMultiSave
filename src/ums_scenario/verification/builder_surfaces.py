"""Match saved, validated and restored UI builder slots in packed scripts."""
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


class BuilderIndex:
    """Scan once per script. Keep duplicate definitions visible to every check."""

    def __init__(self, words):
        from collections import Counter, defaultdict
        self.factories = defaultdict(list)
        self.presence = Counter()
        self.list_calls = defaultdict(set)
        for i, word in enumerate(words):
            if word.startswith("UMSX_UI"):
                if words[i+1:i+4] == ["(", ")", "{"]:
                    self.factories[word, False].append(i+3)
                elif words[i+1:i+6] == ["(", "int", "i0", ")", "{"]:
                    self.factories[word, True].append(i+5)
            elif word in ("==", "!=") and 0 < i < len(words)-1:
                if words[i-1] == "c_invalidDialogId":
                    self.presence[words[i+1]] += 1
                elif words[i+1] == "c_invalidDialogId":
                    self.presence[words[i-1]] += 1
            elif word == "(" and i and words[i-1].endswith(("Item", "Items", "ItemCount")):
                # The AST accepts only scalar identifiers and member paths.
                j = i+2
                while j < len(words) and words[j] == ".":
                    j += 2
                if j < len(words) and words[j] == ",":
                    self.list_calls["".join(words[i+1:j])].add(words[i-1])

    def starts(self, key, indexed=False):
        return self.factories.get(("UMSX_UI"+key, indexed), ())


def isolated_owners(rows, entries, words, ends, occupied, index):
    """An isolated slot must have an emitted factory publishing its own ID."""
    records = [r.split("\t") for r in rows if r.startswith("IsolatedBuilder50\t")]
    if not records:
        return set()
    surfaces = {tuple(r[1:]) for r in entries}
    seen = set()
    for _, kind, path, key in records:
        row = f"Partial\tDialog\t{path}\tAST isolated UI lifetime, live properties only"
        bodies = [words[start+1:ends[start]] for start in index.starts(key)]
        assignment = [t.text for t in tokens(path+"=DialogLastCreated();")]
        if (kind != "Dialog" or path in seen or path in occupied or rows.count(row) != 1
                or (kind, path, key) not in surfaces or len(bodies) != 1
                or sum(bodies[0][i:i+len(assignment)] == assignment
                       for i,w in enumerate(bodies[0]) if w == assignment[0] and
                       (i == 0 or bodies[0][i-1] in (";", "{", "}"))) != 1):
            raise ValueError("Invalid isolated builder "+path)
        seen.add(path)
    return seen


def verify_inputs(stream, rows):
    """Match literal parameters to the start of the right factory body."""
    from .packed_tokens import compact_script
    entries = [row.split("\t") for row in rows if row.startswith("WindowInputs50\t")]
    if not entries:
        return
    packed = compact_script(stream)
    seen = set()
    for _, kind, path, helper, values in entries:
        fields = [item.split("=", 1) for item in values.split(",")]
        if (kind != "Dialog" or path in seen or not helper.isidentifier()
                or len({item[0] for item in fields}) != len(fields)):
            raise ValueError("Invalid dialog input inventory "+path)
        seen.add(path)
        locals_ = "".join(f"int{name}={value};" for name,value in fields)
        key = binding_key(path, kind)
        if packed.count(f"voidUMSX_UI{key}(){{"+locals_+"if(DialogCreate(") != 1:
            raise ValueError("Changed dialog parameters "+path)


def verify(stream, ends, rows, *, packed_script=False):
    verify_inputs(stream, rows)
    entries = [r.split("\t") for r in rows if r.startswith("BuilderSurface50\t")]
    conditional = [r.split("\t") for r in rows if r.startswith("ConditionalWindow50\t")]
    promoted = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
                and "\tConditional startup dialog." in r}
    if (len(conditional)!=len(promoted) or {r[2] for r in conditional}!=promoted
            or not promoted<={r[2] for r in entries}):
        raise ValueError("Incomplete conditional dialog inventory")
    retained = [r.split("\t") for r in rows if r.startswith(("RetainedWindow50\t","PresenceWindow50\t"))]
    pending = {r.split("\t")[2] for r in rows if r.startswith("Partial\tDialog\t") and "\tRetained dialog." in r}
    proven = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
              and "\tRetained family history." in r}
    if pending & proven:
        raise ValueError("Conflicting history verdicts")
    pending |= proven
    if (len(retained)!=len(pending) or {r[2] for r in retained}!=pending or promoted & pending
            or not pending<={r[2] for r in entries}):
        raise ValueError("Incomplete retained dialog inventory")
    histories = [r.split("\t") for r in rows if r.startswith("FamilyHistory50\t")]
    if {r[2] for r in histories} != proven:
        raise ValueError("Missing or unexpected history proof")
    if histories and not retained:
        raise ValueError("Missing retained family")
    sequences = [r.split("\t") for r in rows if r.startswith("PairHistory50\t")]
    claims = [tuple(r.split("\t")[1:3]) for r in rows
              if r.startswith("Supported\t") and "\tPaired image history." in r]
    expected = [(kind,r[i]) for r in sequences for kind,i in (("Dialog",1),("Control",2)) if len(r)==6]
    if sorted(claims)!=sorted(expected):
        raise ValueError("Inconsistent pair history coverage")
    if sequences and histories:
        raise ValueError("Conflicting history dispatchers")
    if not sequences and not histories and any(t.text=="UMSF50_Publish" for t in stream):
        raise ValueError("Unreported family history")
    image_pairs = [r.split("\t")[1:3] for r in rows if r.startswith("ImagePair\t")]
    if sequences and not image_pairs:
        raise ValueError("Missing pair history owners")
    from . import parked_windows
    parked, parked_owners = parked_windows.inventory(rows, entries, promoted | pending)
    if not entries and not image_pairs:
        if (any(t.text in ("UMSF50_BuilderSurface", "UMSF50_JournalList") for t in stream)
                or any(r.startswith(("IsolatedBuilder50\t", "JournalList50\t")) for r in rows)):
            raise ValueError("Unreported UI builder surface")
        return
    words = [t.text for t in stream]
    # Maps with only simple surfaces need no positional index.
    indexed = (conditional or retained or sequences or
               any(r.startswith(("IsolatedBuilder50\t", "JournalList50\t")) for r in rows))
    index = BuilderIndex(words if indexed else ())
    from .packed_tokens import compact_script
    packed = compact_script(stream)
    verify_scroll_windows(rows, conditional, words, ends, packed_script=packed_script)
    for helper in ("WindowGraph49","BuilderSurface50"):
        source = galaxy(helper)
        # Compilation instruments engine destroys and dynamic data table keys.
        variants = (source, source.replace("DialogDestroy(id)", "UMSX_DialogDestroy(id)"),
                    index_table_names(source))
        bodies = {"".join(t.text for t in tokens(v)) for v in variants}
        if sum(packed.count(body) for body in bodies)!=1:
            raise ValueError("Changed builder validation "+helper)
    from .packed_tokens import phase_bodies
    phases = phase_bodies(stream, ends, ("UMS_AutoPrepareFields", "UMSX_Prepare"))
    from . import journal_lists
    journal_owners = journal_lists.verify(rows, words, ends, packed, phases, packed_script, index)
    parked_windows.verify(parked, rows, words, ends, packed, phases, packed_script)
    isolated = isolated_owners(rows, entries, words, ends, promoted | pending | parked_owners, index)
    seen=set()
    if image_pairs:
        from .image_pairs import verify_surfaces
        verify_surfaces(words, packed, phases, image_pairs)
    if words.count("UMSF50_BuilderSurface")!=2*len(entries)+1+bool(image_pairs):
        raise ValueError("Incomplete UI builder surface inventory")
    for _,kind,field,key in entries:
        if (kind!="Dialog" or key in seen or binding_key(field,kind)!=key or
                field not in promoted | pending | parked_owners | isolated | journal_owners and f"Partial\tDialog\t{field}\tUI-only builder and live controls" not in rows):
            raise ValueError("Invalid UI builder surface "+field)
        seen.add(key)
        prefix = f'k="{key}";'
        checks = {
            "UMS_AutoSave":prefix+f'UMS_SaveBool(k+"Live",{field}>0);',
            "UMS_AutoCheckFields":f'if(!UMSF50_BuilderSurface("{key}",0,true)){{returnfalse;}}',
            "UMS_AutoPrepareFields":prefix+f'if(UMS_LoadBool(k+"Live")&&{field}<=0){{UMSX_UI{key}();}}',
            "UMS_AutoRestore":prefix+f'if(!UMSF50_BuilderSurface(k,{field},false)){{return;}}',
        }
        for phase,guard in checks.items():
            if phases.get(phase,"").count(guard)!=1:
                raise ValueError(f"Missing UI builder check {field} in {phase}")

    if sequences:
        verify_pair_history(sequences, image_pairs, packed, phases, words, ends, packed_script, index)
    if histories:
        verify_history(histories, retained, rows, packed, phases, words, ends, packed_script, index)
    if conditional or retained:
        if packed.count("".join(t.text for t in tokens(galaxy("ConditionalChild50"))))!=1:
            raise ValueError("Damaged conditional family validator")
        for record in conditional+retained:
            verify_family(record,rows,words,ends,phases,packed,packed_script, index)


def verify_scroll_windows(rows, conditional, words, ends, *, packed_script):
    """Match the one-shot dispatcher to its exact wait worker and child."""
    frames = {r.split("\t")[1]:r.split("\t")[2:4] for r in rows if r.startswith("ScrollFrame50\t")}
    expected = {(parent,child,root) for _,_,parent,_,root,child in conditional if child in frames}
    seen = set()
    for line in rows:
        if not line.startswith("ScrollWindow50\t"):
            continue
        _,parent,child,root,worker,action = line.split("\t")
        key = parent,child,root
        proof = f"Supported\ttrigger\t{worker}\tSingle startup binding {action}, no subscriptions."
        if (key not in expected or key in seen or frames[child]!=[parent,action]
                or sum(r.startswith(proof) for r in rows)!=1):
            raise ValueError("Invalid scroll window ownership "+parent)
        seen.add(key)
        if not packed_script:
            continue
        assignments = [words[i+2] for i,w in enumerate(words[:-5]) if w=="uwMap"
                       and words[i+1]=="[" and words[i+3:i+6]==["]","=",root]]
        if len(assignments)!=1 or not assignments[0].isdecimal():
            raise ValueError("Missing scrolling startup worker "+root)
        owner = "UMSW_Run"+assignments[0]
        bodies = [i+3 for i,w in enumerate(words) if w==owner and words[i+1:i+4]==["(",")","{"]]
        calls = [i for i,w in enumerate(words) if w=="UMSW_Call" and
                 words[i+1:i+10]==["(","uwSlot",",",worker,",","true",",","true",")"]]
        initial = ["int",child,"=","c_invalidDialogControlId",";"]
        if (len(bodies)!=1 or len(calls)!=1 or not bodies[0]<calls[0]<ends[bodies[0]]
                or sum(words[i:i+5]==initial for i,w in enumerate(words) if w=="int")!=1):
            raise ValueError("Missing scrolling dispatch or initial sentinel "+parent)
    if seen!=expected:
        raise ValueError("Missing scroll window evidence")


def verify_family(record,rows,words,ends,phases,packed,packed_script, index):
    from ..compiler.dialogs import retirement
    _,kind,parent,callback,trigger,roster = record
    children = roster.split(",")
    key = binding_key(parent,kind)
    startup = f"Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit."
    bindings = [r.split("\t")[2] for r in rows if r.startswith("BuilderControl49\tControl\t")
                and r.split("\t")[3]==parent and r.split("\t")[5]=="Child"]
    recurring=record[0] in ("RetainedWindow50","PresenceWindow50")
    if record[0]=="PresenceWindow50" and packed_script:
        tests = index.presence[parent]
        if not tests or str(tests)!=trigger:
            raise ValueError("Missing or changed dialog presence tests "+parent)
    if recurring and (not trigger.isdecimal() or int(trigger)<1 or not callback):
        raise ValueError("Invalid retained dialog reference "+parent)
    if (kind!="Dialog" or len(set(children))!=len(children) or sorted(children)!=sorted(bindings)
            or (not recurring and not any(r.startswith(startup) for r in rows))):
        raise ValueError("Invalid conditional ownership "+parent)
    definitions = index.starts(key)
    if len(definitions)!=1:
        raise ValueError("Missing conditional builder "+parent)
    start=definitions[0]
    assigned = [words[i-2] for i in range(start+2,ends[start])
                if words[i]=="DialogControlLastCreated" and words[i-1]=="="]
    if assigned!=children:
        raise ValueError("Changed conditional child order "+parent)
    lines=[]
    retirement(lines,[],{parent:children},set(children),set())
    if len(lines)!=1 or packed.count("".join(t.text for t in tokens(lines[0])))!=1:
        raise ValueError("Broken conditional family retirement "+parent)
    before=phases["UMS_AutoCheckFields"]
    for child in children:
        ck=binding_key(child,"Control")
        recorded = any(r.startswith(f"Supported\tControl\t{child}\t") for r in rows)
        pending = (recurring and f"RefreshMeter50\tControl\t{child}\t{parent}" in rows and
                   f"Partial\tControl\t{child}\tMeter properties checked. Generation history pending." in rows)
        if (not (recorded or pending) or
                before.count(f'if(!UMSF50_ConditionalChild("{key}","{ck}")){{returnfalse;}}')!=1):
            raise ValueError("Missing conditional child proof "+child)
    retire=f'elseif(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}'
    if phases["UMS_AutoPrepareFields"].count(retire)!=1:
        raise ValueError("Missing retirement "+parent)
    for phase,mode in [("Save","true"),("Restore","false")]:
        checks = "".join(f'if(!UMSF50_ConditionalPair(k,{parent},{child},{mode})){{return;}}' for child in children)
        if phases["UMS_Auto"+phase].count(checks)!=1:
            raise ValueError("Incomplete conditional pair checks "+parent)


def _recipe_matches(body, digest, packed_script):
    """Match the original constructor or its complete observer projection.

    Raw adapters are checked before the presentation pass in tests. A packed
    map must route every journaled call through its registered observer.
    Only callee tokens participate. Keep literal values, argument order,
    identifiers and failure guards in the original fingerprint.
    """
    from ..analysis.actions import SCRIPT_ACTIONS
    from .window_art import _fingerprint
    observed = frozenset(SCRIPT_ACTIONS)
    mode = True if packed_script else None
    original = list(body)
    for i, word in enumerate(body[:-1]):
        name = word.removeprefix("UMSX_")
        if body[i+1] != "(" or name not in observed:
            continue
        wrapped = name != word
        if mode is not None and wrapped != mode:
            return False
        mode = wrapped
        original[i] = name
    return _fingerprint(original) == digest


def verify_history(histories, retained, rows, packed, phases, words, ends, packed_script, index):
    """Match the actual allocation, older child slots and the four I/O phases."""
    from ..compiler.family_history import HISTORY_KINDS, render
    owners = {r[2]:r[5] for r in retained}
    kinds = {(r[3],r[2]):r[4] for r in (line.split("\t") for line in rows)
             if r[0]=="BuilderControl49" and r[5]=="Child"}
    plans = {}
    for _,kind,path,children,digest in histories:
        if path in plans or kind!="Dialog" or owners.get(path)!=children:
            raise ValueError("Invalid history family "+path)
        key=binding_key(path,kind)
        calls = index.starts(key)
        if len(calls)!=1 or not _recipe_matches(words[calls[0]+1:ends[calls[0]]], digest, packed_script):
            raise ValueError("Changed retained constructor "+path)
        if packed.count(f'{path}=UMSF50_Publish("{key}",{path},DialogLastCreated());')!=1:
            raise ValueError("Missing family publication "+path)
        plans[path]=[(c,kinds.get((path,c))) for c in children.split(",")]
        if any(t not in HISTORY_KINDS for _,t in plans[path]):
            raise ValueError("Invalid history member type "+path)
    _history_runtime(render(plans),packed,phases)


def verify_pair_history(records, pairs, packed, phases, words, ends, packed_script, index):
    from ..compiler.pair_history import publication, render

    plans = {}
    for _, path, child, size, selector, digest in records:
        axis = "" if selector=="-" else selector
        if ([path,child] not in pairs or path in plans or not size.isdecimal()
                or not 1<=int(size)<=64 or (axis and not axis.isidentifier())
                or bool(axis)!=("[i0]" in path) or (not axis and size!="1")):
            raise ValueError("Invalid pair history "+path)
        plans[path]=(child,int(size))
        key=binding_key(path,"Dialog")
        if axis:
            for phase in ("UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoRestore","UMS_AutoPrepareFields","UMSX_Prepare"):
                field = binding_key(child,"Control") if phase=="UMSX_Prepare" else key
                loop = f'i0=0;while(i0<{size}){{k="{field}"+"_"+IntToString(i0);'
                if phases.get(phase,"").count(loop)!=1:
                    raise ValueError("Wrong pair history extent in "+phase+" for "+path)
        starts = index.starts(key, bool(axis))
        from .window_art import _fingerprint
        body = words[starts[0]+1:ends[starts[0]]] if len(starts)==1 else []
        # Pair cleanup is already instrumented in the source adapter.
        # Only the image creation target changes during packing.
        if (_fingerprint(body)!=digest or
                (packed_script and body.count("UMSX_libNtve_gf_CreateDialogItemImage")!=1)):
            raise ValueError("Changed image pair constructor "+path)
        owner = path.replace("[i0]",f"[{axis}]")
        image = child.replace("[i0]",f"[{axis}]")
        expected = f"{owner}={publication(path,axis)}DialogLastCreated());{image}=DialogControlLastCreated();"
        if packed.count(expected)!=1:
            raise ValueError("Missing or repeated image pair publication "+path)
    if packed.count("UMSF50_Publish(")!=2+len(plans):
        raise ValueError("Unexpected pair publication")
    if len(plans)!=len(pairs) or sum(n for _,n in plans.values())>64:
        raise ValueError("Incomplete image pair sequence")
    _history_runtime(render(plans),packed,phases)


def _history_runtime(bodies,packed,phases):
    for code in [galaxy("FixedWindow49"),*bodies]:
        variants={"".join(t.text for t in tokens(s)) for s in (code,index_table_names(code))}
        if sum(packed.count(body) for body in variants)!=1:
            raise ValueError("Invalid retained history implementation "+code[:45])
    for step,phase in enumerate(("Save","CheckFields","Restore","PrepareFields")):
        result="returnfalse" if step==1 else "return"
        if phases.get("UMS_Auto"+phase,"").count(f"if(!UMSF50_FamilyHistory({step})){{{result};}}")!=1:
            raise ValueError("Missing retained history phase "+phase)
