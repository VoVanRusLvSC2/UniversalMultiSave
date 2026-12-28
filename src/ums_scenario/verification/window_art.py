"""Bind immutable art, draw order and failure cleanup to the compiled window."""

import hashlib
import json

from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def _fingerprint(words):
    # The packer instruments NativeLib control creation. Only normalize that
    # specific call target, never the texture string or the cleanup handler.
    names = {"UMSX_libNtve_gf_CreateDialogItem" + kind for kind in ("Label","Button","Image","CheckBox")}
    names.add("UMSX_libNtve_gf_SetDialogItemStyle")
    normalized = [word.removeprefix("UMSX_") if word in names and words[i+1:i+2] == ["("] else word
                  for i, word in enumerate(words)]
    return hashlib.sha256(json.dumps(normalized, separators=(",", ":")).encode()).hexdigest()


def describe(parent, recipe):
    from ..compiler.dialogs import guarded_recipe
    key = binding_key(parent, "Dialog")
    body = guarded_recipe(recipe, key)
    return _fingerprint([t.text for t in tokens(body)])


def verify(words, ends, entries):
    if not entries:
        return
    expected = {}
    for parent, digest in entries:
        key = binding_key(parent, "Dialog")
        if "UMSX_UI"+key in expected:
            raise ValueError(f"Duplicate artwork constructor for {parent}")
        release = galaxy("RetireDialog").replace("@key",key).replace("@owner",parent)
        release = release.replace("@parameters","").replace("@suffix","").replace("@checks","").replace("@release","")
        expected["UMSX_Retire"+key] = (parent, [t.text for t in tokens(release)])
        expected["UMSX_UI"+key] = (parent, digest)
    names = set(expected)
    for i, name in enumerate(words):
        if name not in names or words[i-1] != "void":
            continue
        if name not in expected or words[i+1:i+4] != ["(",")","{"]:
            raise ValueError(f"Unexpected art definition {name}")
        parent, proof = expected.pop(name)
        stop = ends[i+3]
        if isinstance(proof, list):
            if words[i-1:stop+1] != proof:
                raise ValueError(f"Changed artwork retirement for {parent}")
        elif _fingerprint(words[i+4:stop]) != proof:
            raise ValueError(f"Changed artwork constructor for {parent}")
    if expected:
        raise ValueError("Missing artwork functions "+", ".join(sorted(expected)))
