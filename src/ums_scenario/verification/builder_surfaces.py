"""Pass packed script tokens and map evidence to the native dialog verifier."""
from ..native import core


_recipe_matches = core.recipe_matches


def verify_inputs(stream, rows):
    core.verify_builder_inputs([t.text for t in stream], rows)


def verify_scroll_windows(rows, conditional, words, ends, *, packed_script):
    evidence = [r for r in rows if not r.startswith("ConditionalWindow50\t")]
    evidence.extend("\t".join(r) for r in conditional)
    core.verify_scroll_windows(words, evidence, packed_script)


def verify(stream, ends, rows, *, packed_script=False):
    core.verify_builders([t.text for t in stream], rows, packed_script)
