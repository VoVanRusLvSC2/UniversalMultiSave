"""Indexed checks must preserve the identity of tokens, scripts and archives."""
from pathlib import Path
from tempfile import TemporaryDirectory

from ums_scenario.parser.lexer import tokens
from ums_scenario.verification.archive_scripts import ArchiveScripts, component_tokens
from ums_scenario.verification.packed_tokens import (
    PackedTokens, compact_script, has_word, matching_names, matching_positions,
)

script = """// UMSM50_ResolveGhost()
void Run(){
    UMSM50_ResolveA();
    UMSM50_ResolveB();
    UMSM50_ResolveA();
    Print("UMSM50_ResolveQuoted");
}
"""
raw = list(tokens(script))
stream = PackedTokens(raw)
prefix = "UMSM50_Resolve"
assert list(matching_positions(iter(raw), prefix)) == [5, 9, 13]
for view in (stream, raw):
    assert has_word(view, prefix+"B")
    assert not has_word(view, prefix)
    assert matching_names(view, prefix)=={prefix+"A",prefix+"B"}
    assert list(matching_positions(view, prefix))==[5,9,13]
    assert not matching_names(view, "UMSM50_ResolveGhost")
    assert compact_script(view)=="".join(t.text for t in raw)
assert stream.counts[prefix+"A"]==2
assert compact_script(stream) is compact_script(stream)
try:
    stream.counts[prefix+"A"]=0
except TypeError:
    pass
else:
    raise AssertionError("Mutable archive counts")

with TemporaryDirectory() as work:
    root = Path(work)
    main = root / "MapScript.galaxy"
    main.write_text(script, encoding="utf-8-sig")
    (root/"Library.GALAXY").write_text(script, encoding="utf-8")
    (root/"Other.txt").write_text(script, encoding="utf-8")
    old = ArchiveScripts(root, script)
    assert list(old)==[script,script]
    assert any(component_tokens(old,s) is old.tokens_for(script) for s in old)
    main.write_text('include "Library"', encoding="utf-8")
    new = ArchiveScripts(root, 'include "Library"')
    assert list(old)==[script,script]
    assert sorted(new)==sorted([script,'include "Library"'])
    assert not matching_names(new.tokens_for(new.game),prefix)
    assert matching_names(new.tokens_for(script),prefix)=={prefix+"A",prefix+"B"}
print("PASS immutable per-archive lookup, occurrences, physical includes and replaced scripts")

# Only whitespace, comments and quoted literals can advance the line counter.
sample = 'int a;\r\n/* multi\nline */\nFoo("a\nb", 3.14); // ignored\nEnd();'
assert [(t.text, t.line) for t in tokens(sample) if t.kind == "name"] == [
    ("int", 1), ("a", 1), ("Foo", 4), ("End", 6),
]
for suffix in ('"open', '/*open'):
    try:
        list(tokens(sample + "\n" + suffix))
    except ValueError as exc:
        assert str(exc).endswith("line 7")
    else:
        raise AssertionError("Missing scanner diagnostic")
