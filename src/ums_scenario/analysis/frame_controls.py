"""Identify registered UI handles which must not enter integer wait slots."""
from dataclasses import dataclass
import json

from ..frontend.recovery_ast import index, _query
from ..parser.lexer import tokens


@dataclass(frozen=True)
class FrameControls:
    """Map-wide constructor evidence plus names that shadow SDK actions."""

    controls: frozenset
    shadowed: frozenset

    @classmethod
    def from_sources(cls, sources):
        sources = tuple(sources)
        if not any("DialogControl" in text for text in sources):
            return cls(frozenset(), frozenset())
        candidates, rejected, shadowed = set(), set(), set()
        for source in sources:
            tree = index(source)
            if tree["errors"]:
                return cls(frozenset(), frozenset())
            shadowed.update(name for _, _, name in tree["functions"] if "Dialog" in name)
            facts = tree.get("widgets", {})
            rejected.update(facts.get("invalidWrites", ()))
            for field, role, _ in facts.get("registrations", []) + facts.get("directWidgets", []):
                if role != "Control":
                    rejected.add(field)
                elif field.isidentifier():
                    candidates.add(field)
        return cls(frozenset(candidates - rejected), frozenset(shadowed))

    def classify(self, actions, variables, declarations=""):
        if not self.controls or not variables or "Dialog" not in actions:
            return {}
        local_names = {token.text for token in tokens(declarations) if token.text.isidentifier()}
        controls = [name for name in sorted(self.controls - local_names) if name in actions]
        if not controls:
            return {}
        source = "void CheckFrame(){\n" + actions + "\n}"
        result = _query(
            "umsFrameControls", source, json.dumps(sorted(variables)),
            json.dumps(controls), json.dumps(sorted(self.shadowed | local_names)),
        )
        return dict(json.loads(result))


def control_stores(fields, handles, actions, count, lines):
    """Clear consumed handles on park without sharing storage with integers.

    Bank barriers replay their bank expression. Keep its non-control locals
    intact. A control used there would not pass the SDK-only read proof.
    Unknown suspension points retain all handles.
    """
    from .liveness import live_after_wait
    if not handles or not lines:
        return fields
    by_line = {}
    try:
        live_after_wait(actions, by_line)
    except ValueError:
        return fields
    stores = {}
    for pc in range(1, count + 1):
        live = by_line.get(lines.get(pc))
        if live is None:
            stores[pc] = fields
        else:
            stores[pc] = [
                ("0" if name in handles and name not in live else name, slot)
                for name, slot in fields
            ]
    return stores


class FrameBindings(dict):
    """Keep liveness alongside each tentative worker until it is committed."""

    def __init__(self):
        super().__init__()
        self.steps = {}

    def record_steps(self, owner, stores, count):
        self.steps[owner] = {}
        if not isinstance(stores, dict) or set(stores) != set(range(1, count+1)):
            return
        for local, cell, field in self[owner]:
            live = []
            for pc in range(1, count+1):
                values = [value for value, slot in stores[pc] if slot == cell]
                if values == [local]:
                    live.append(pc)
                elif values != ["0"]:
                    break
            else:
                if live:
                    self.steps[owner][field] = tuple(live)
