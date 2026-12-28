"""Shared, per-archive views for independent packed Galaxy checks."""
from collections import Counter
from functools import cached_property
from types import MappingProxyType


class PackedTokens(tuple):
    """Retain the original token order and line numbers for diagnostics.

    The index belongs to this immutable stream. A second script, even one
    with the same map name, has no way to reuse the first script's tokens.
    """

    @cached_property
    def counts(self):
        return MappingProxyType(Counter(token.text for token in self))

    @cached_property
    def compact(self):
        return "".join(token.text for token in self)


def compact_script(stream):
    if isinstance(stream, PackedTokens):
        return stream.compact
    return "".join(token.text for token in stream)


def matching_names(stream, prefix):
    """Distinct spellings only. Never use this for occurrence counts."""
    words = stream.counts if isinstance(stream, PackedTokens) else (t.text for t in stream)
    return {word for word in words if word.startswith(prefix)}


def has_word(stream, word):
    if isinstance(stream, PackedTokens):
        return word in stream.counts
    return any(token.text == word for token in stream)


def matching_positions(stream, prefix):
    if not isinstance(stream, PackedTokens):
        for i, token in enumerate(stream):
            if token.text.startswith(prefix):
                yield i
        return
    # Most optional features are absent. Skip the positional scan only
    # after checking every distinct spelling, including unknown suffixes.
    names = matching_names(stream, prefix)
    if names:
        for i, token in enumerate(stream):
            if token.text in names:
                yield i


def phase_bodies(stream, ends, extra=()):
    """Index the actual definitions, ignoring prototypes and calls."""
    names = {"UMS_AutoSave", "UMS_AutoRestore", "UMS_AutoCheckFields", *extra}
    phases = {}
    for i, token in enumerate(stream):
        if token.text not in names or i+1 >= len(stream) or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if start < len(stream) and stream[start].text == "{":
            if token.text in phases:
                raise ValueError("Duplicate field phase "+token.text)
            phases[token.text] = compact_script(stream[start+1:ends[start]])
    return phases
