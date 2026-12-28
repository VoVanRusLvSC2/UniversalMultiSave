"""Cross-check the original list literal order with the packed journal writes."""
import json
import re

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def _decimal(value):
    return value.isascii() and value.isdecimal() and (value=="0" or not value.startswith("0"))


def _layout_tokens(payload):
    """Match only journaled setters on the same all-player cursor."""
    actions = json.loads(payload)
    if not isinstance(actions, list) or not actions:
        raise ValueError("Invalid list placement")
    words = []
    for action in actions:
        if not isinstance(action, list) or not action or not all(isinstance(v, str) for v in action):
            raise ValueError("Invalid list setter")
        op, *args = action
        visible = op == "DialogControlSetVisible" and args in (["true"], ["false"])
        size = op == "DialogControlSetSize" and len(args) == 2
        position = (op == "DialogControlSetPosition" and len(args) == 3
                    and re.fullmatch(r"c_anchor\w+", args[0]))
        if not visible and not ((size or position) and all(re.fullmatch(r"-?(0|[1-9][0-9]*)", v)
                                                         for v in args[-2:])):
            raise ValueError("Unexpected list layout operation")
        words.extend(["UMSX_"+op, "(", "DialogControlLastCreated", "(", ")", ",",
                      "PlayerGroupAll", "(", ")"])
        for value in args:
            words.append(",")
            words.extend(t.text for t in tokens(value))
        words.extend([")", ";"])
    return words


def _verify_writers(words, field, payload):
    """Match the named edits outside construction with their seat and text."""
    edits = json.loads(payload)
    if not isinstance(edits, list) or not edits:
        raise ValueError("Missing list edits "+field)
    target = [t.text for t in tokens(field)]
    expected = []
    for edit in edits:
        if not isinstance(edit, list) or len(edit)!=2 or edit[0] not in ("all","event"):
            raise ValueError("Invalid list edit "+field)
        audience, label = edit
        scope = ["PlayerGroupAll", "(", ")"] if audience=="all" else [
            "PlayerGroupSingle", "(", "EventPlayer", "(", ")", ")"]
        action = ["UMSX_RemoveAllItems" if label is None else "UMSX_AddItem", "(", *target, ",", *scope]
        if isinstance(label,dict):
            if (set(label)!={"lookup","field"} or
                    not all(isinstance(s,str) and re.fullmatch(r"[a-zA-Z_]\w*",s) for s in label.values())):
                raise ValueError("Invalid named list lookup "+field)
            action.extend([",",label["lookup"],"(",label["field"],"[","EventPlayer","(",")","]",")"])
        elif label is not None:
            if not isinstance(label,str) or not label.startswith('"') or not label.endswith('"'):
                raise ValueError("Invalid named list label "+field)
            action.extend([",", "StringExternal", "(", label, ")"])
        expected.append(action+[")",";"])
    if not any(row[0]=="UMSX_AddItem" for row in expected):
        raise ValueError("No insertion for "+field)
    writers = {"UMSX_AddItem", "UMSX_RemoveAllItems", "DialogControlAddItem", "DialogControlRemoveAllItems"}
    prefix = ["(", *target, ","]
    seen = 0
    for i, word in enumerate(words):
        if word not in writers or words[i+1:i+1+len(prefix)]!=prefix:
            continue
        if seen>=len(expected) or words[i:i+len(expected[seen])]!=expected[seen]:
            raise ValueError("Changed named list edit "+field)
        seen+=1
    if seen!=len(expected):
        raise ValueError("Missing named list edit "+field)


def verify_rows(words, rows, fields, children=()):
    if set(fields).intersection(children):
        raise ValueError("Duplicate list owner")
    pending = set(fields).union(children)
    layouts = {}
    writers = set()
    for row in rows:
        if row.startswith("ListWriters50\t"):
            _, role, field, payload = row.split("\t")
            if role!="Control" or field not in pending or field in writers:
                raise ValueError("Invalid list writer "+field)
            _verify_writers(words, field, payload)
            writers.add(field)
        if row.startswith("ListLayout50\t"):
            _, role, field, layout = row.split("\t")
            if role!="Control" or field not in pending or field in layouts:
                raise ValueError("Invalid list layout owner "+field)
            layouts[field] = _layout_tokens(layout)
    runtime = "".join(t.text for t in tokens(galaxy("GraphControl49")))
    if "".join(words).count(runtime)!=1:
        raise ValueError("Changed registered list runtime")

    # The replay factory binds an empty control. Only the original publication
    # should populate it; the restore pass gets the labels from the bank.
    claims = {}
    direct = []
    owners = {r.split("\t")[2]:r.split("\t")[3] for r in rows if r.startswith("BuilderControl49\tControl\t")}
    host = {}
    depth = 0
    function = ""
    for i, word in enumerate(words):
        if word=="{":
            if depth==0:
                function = words[i-3] if i>=4 and words[i-4]=="void" and words[i-2:i]==["(",")"] else ""
            depth+=1
        elif word=="}":
            depth-=1
        if children and word=="DialogControlLastCreated" and i and words[i-1]=="=":
            direct.append(i)
            host[i] = function
        if word=="UMSL47_Claim" and words[i+1:i+2]==["("] and i+2<len(words):
            claims.setdefault(words[i+2], []).append(i)
    for row in rows:
        if not row.startswith(("RegisteredRows50\t","BuilderRows50\t")):
            continue
        route, role, field, selected, packed, *offset = row.split("\t")
        local = field in children
        if local!=(route=="BuilderRows50") or (local and not offset):
            raise ValueError("Wrong list route "+field)
        if offset and (len(offset)!=1 or not _decimal(offset[0]) or (not local and int(offset[0])<1)):
            raise ValueError("Invalid list publication "+field)
        position = int(offset[0]) if offset else 0
        labels = json.loads(packed)
        if (role!="Control" or field not in pending or not isinstance(labels,list)
                or (not labels)!=(field in writers) or (not labels and field not in layouts)
                or not _decimal(selected) or int(selected)>len(labels)):
            raise ValueError("Invalid list constructor "+field)
        key = '"'+binding_key(field,role)+'"'
        prefix = [t.text for t in tokens(field+"=")]
        claim = prefix + ["UMSL47_Claim","(",key,",","true",",","UMSL47_DialogControlLastCreated","(",")",")",";"]
        if local:
            claim = prefix + ["DialogControlLastCreated","(",")",";"]
        actions = []
        for label in labels:
            if not isinstance(label,str) or not label.startswith('"') or not label.endswith('"'):
                raise ValueError("Invalid list label "+field)
            actions.append(["UMSX_AddItem","(","DialogControlLastCreated","(",")",",","PlayerGroupAll",
                            "(",")",",","StringExternal","(",label,")",")",";"])
        if int(selected):
            actions.append(["DialogControlSelectItem","(","DialogControlLastCreated","(",")",",",
                            "PlayerGroupAll","(",")",",",selected,")",";"])
        if position>len(actions):
            raise ValueError("List publication past last write "+field)
        # Compare around this field's exact claim. A matching list of
        # labels elsewhere in the script cannot satisfy either side.
        prior = [word for action in actions[:position] for word in action]
        after = [word for action in actions[position:] for word in action]
        if position and field in layouts:
            raise ValueError("Layout splits localized rows "+field)
        sequence = prior + claim + layouts.get(field, []) + after
        # A family factory can repeat the initial layout. Require the
        # original assignment independently, even if the replay is identical.
        parent = owners.get(field)
        factory = "UMSX_UI"+binding_key(parent, "Dialog") if parent else None
        child = "UMSX_Child"+binding_key(field, "Control")
        hits = 0
        replayed = 0
        for anchor in (direct if local else claims.get(key, ())):
            start = anchor-len(prefix)-len(prior)
            if local and words[anchor-len(prefix):anchor]==prefix:
                if host[anchor]==child:
                    continue
                if host[anchor]==factory:
                    if field in writers:
                        actual = words[start:start+len(sequence)]
                        # Before the presentation pass the replay factory may
                        # still contain the native spelling of these setters.
                        raw = claim + [w.removeprefix("UMSX_") for w in layouts[field]]
                        if actual!=sequence and actual!=raw:
                            raise ValueError("Changed empty list factory "+field)
                        replayed+=1
                    continue
            if start<0 or words[start:start+len(sequence)]!=sequence:
                continue
            following = words[start+len(sequence):start+len(sequence)+1]
            if following in (["UMSX_AddItem"],["DialogControlAddItem"],["DialogControlSelectItem"]):
                raise ValueError("Extra list constructor write "+field)
            if start>0 and words[start-1:start]==[";"]:
                before = start-2
                while before>=0 and words[before] not in {";", "{", "}"}:
                    before -= 1
                if any(op in words[before+1:start] for op in
                       ("UMSX_AddItem", "DialogControlAddItem", "DialogControlSelectItem")):
                    raise ValueError("Extra row before list publication "+field)
            hits += 1
        if local and field in writers and replayed!=1:
            raise ValueError("Missing or repeated empty list factory "+field)
        if hits!=1:
            raise ValueError("Missing or changed registered list rows "+field)
        pending.remove(field)
    if pending:
        raise ValueError("Missing registered list evidence "+min(pending))
