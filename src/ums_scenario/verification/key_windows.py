"""Bounded token views of generated field adapter calls."""
from collections import defaultdict
import re


def key_windows(stream, keys, window):
    # Match only windows around the relevant key literals. Large maps can
    # contain millions of unrelated tokens and several split save workers.
    routes = defaultdict(list)
    local = re.compile(r"^umsLocal_(k|i[0-9]+)_*$")
    for pos, token in enumerate(stream):
        if token.text in keys:
            routes[token.text].append("".join(local.sub(r"\1", t.text)
                                              for t in stream[pos:pos+window]))
    return routes
