"""Cross-check the original list literal order with the packed journal writes."""
import json

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_rows(words, rows, fields):
    pending = set(fields)
    runtime = "".join(t.text for t in tokens(galaxy("GraphControl49")))
    if "".join(words).count(runtime)!=1:
        raise ValueError("Changed registered list runtime")

    # The replay factory binds an empty control. Only the original publication
    # should populate it; the restore pass gets the labels from the bank.
    claims = {}
    for i, word in enumerate(words):
        if word=="UMSL47_Claim" and words[i+1:i+2]==["("] and i+2<len(words):
            claims.setdefault(words[i+2], []).append(i)
    for row in rows:
        if not row.startswith("RegisteredRows50\t"):
            continue
        _, role, field, selected, packed = row.split("\t")
        labels = json.loads(packed)
        if (role!="Control" or field not in pending or not isinstance(labels,list) or not labels
                or not selected.isdecimal() or int(selected)>len(labels)):
            raise ValueError("Invalid list constructor "+field)
        key = '"'+binding_key(field,role)+'"'
        prefix = [t.text for t in tokens(field+"=")]
        sequence = ["UMSL47_Claim","(",key,",","true",",","UMSL47_DialogControlLastCreated","(",")",")",";"]
        for label in labels:
            if not isinstance(label,str) or not label.startswith('"') or not label.endswith('"'):
                raise ValueError("Invalid list label "+field)
            sequence += ["UMSX_AddItem","(","DialogControlLastCreated","(",")",",","PlayerGroupAll",
                         "(",")",",","StringExternal","(",label,")",")",";"]
        if int(selected):
            sequence += ["DialogControlSelectItem","(","DialogControlLastCreated","(",")",",",
                         "PlayerGroupAll","(",")",",",selected,")",";"]
        hits = 0
        for start in claims.get(key, ()):
            if words[start-len(prefix):start]!=prefix or words[start:start+len(sequence)]!=sequence:
                continue
            following = words[start+len(sequence):start+len(sequence)+1]
            if following in (["UMSX_AddItem"],["DialogControlAddItem"],["DialogControlSelectItem"]):
                raise ValueError("Extra list constructor write "+field)
            hits += 1
        if hits!=1:
            raise ValueError("Missing or changed registered list rows "+field)
        pending.remove(field)
    if pending:
        raise ValueError("Missing registered list evidence "+min(pending))
