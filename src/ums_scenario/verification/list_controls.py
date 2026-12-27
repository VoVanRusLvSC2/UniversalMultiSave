"""Cross-check the original list literal order with the packed journal writes."""
import json

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def _decimal(value):
    return value.isascii() and value.isdecimal() and (value=="0" or not value.startswith("0"))


def verify_rows(words, rows, fields, children=()):
    if set(fields).intersection(children):
        raise ValueError("Duplicate list owner")
    pending = set(fields).union(children)
    runtime = "".join(t.text for t in tokens(galaxy("GraphControl49")))
    if "".join(words).count(runtime)!=1:
        raise ValueError("Changed registered list runtime")

    # The replay factory binds an empty control. Only the original publication
    # should populate it; the restore pass gets the labels from the bank.
    claims = {}
    direct = []
    for i, word in enumerate(words):
        if children and word=="DialogControlLastCreated" and i and words[i-1]=="=":
            direct.append(i)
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
        if (role!="Control" or field not in pending or not isinstance(labels,list) or not labels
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
        sequence = prior + claim + after
        hits = 0
        for anchor in (direct if local else claims.get(key, ())):
            start = anchor-len(prefix)-len(prior)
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
        if hits!=1:
            raise ValueError("Missing or changed registered list rows "+field)
        pending.remove(field)
    if pending:
        raise ValueError("Missing registered list evidence "+min(pending))
