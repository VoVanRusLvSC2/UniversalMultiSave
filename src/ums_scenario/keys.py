"""Identifiers shared by the UMS12 schema, compiler and journals."""
from .native import core

if core is None:
    import hashlib

    def fingerprint(text):
        return hashlib.sha256(text.encode()).hexdigest()[:16]

    def binding_key(path, kind):
        return "A" + fingerprint(path + kind)
else:
    fingerprint = core.fingerprint
    binding_key = core.binding_key
