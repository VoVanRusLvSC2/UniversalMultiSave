"""Allocate resumable synthetic trigger entries for eligible recursive call edges."""

import re

from ..source import clean
from .frames import MAX_OWNERS


class RecursiveEntries:
    """Reserve entry IDs from the upper end of the actual worker table."""

    def __init__(self, floor, source, cinema, flatten, compile_worker):
        self.floor = floor
        self.source = source
        self.cinema = cinema
        self.flatten = flatten
        self.compile = compile_worker
        self.entries = {}

    def expand(self, body, helpers):
        pending = []
        ids = {name: item[0] for name, item in self.entries.items()}

        def defer(name):
            result, params, code = helpers[name]
            if (
                result != "void"
                or params.strip()
                or re.search(r"\b(?:Event\w+|TriggerGetCurrent)\s*\(", clean(code))
            ):
                raise ValueError("recursive frame needs a stable no-argument entry")
            if name not in ids:
                owner = MAX_OWNERS - len(ids)
                if owner < self.floor:
                    raise ValueError("no free continuation entries")
                ids[name] = owner
                pending.append(name)
            return f"TriggerExecute(uwMap[{ids[name]}],false,true);"

        result = self.flatten(body, helpers, defer)
        staged = {}
        while pending:
            name = pending.pop()
            owner = ids[name]
            entry = (
                "// Actions\nif (!runActions) { return true; }\n"
                + name
                + "();\nreturn true;"
            )
            flat, _ = self.flatten(entry, helpers, defer)
            worker, n, fields = self.compile(
                f"uwMap[{owner}]", flat, owner, self.source, self.cinema
            )
            if len(worker.encode("utf8")) > 256 * 1024:
                raise ValueError("recursive worker exceeds 256 KiB")
            staged[name] = (owner, name, worker, n, fields, "")
        self.entries.update(staged)
        return result
