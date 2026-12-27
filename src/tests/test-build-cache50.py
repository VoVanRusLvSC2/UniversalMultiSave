"""Retain streaming lexer diagnostics and keep author XML separate from cached XML."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from ums_scenario.parser import lexer
from map_io import embed

with TemporaryDirectory() as folder, patch.dict(os.environ, UMS_AST_CACHE=folder):
    large = "/*" + "x" * 4096 + "*/\nvoid F(){Wait(1,0);}"
    partial = lexer.tokens(large)
    assert next(partial).text == "void"
    partial.close()
    assert large not in lexer._recent
    baseline = list(lexer._scan(large))
    assert list(lexer.tokens(large)) == baseline
    with patch.object(lexer, "_scan", side_effect=AssertionError):
        assert list(lexer.tokens(large)) == baseline
    bad = large + '\n"'
    for _ in range(2):
        try:
            list(lexer.tokens(bad))
        except ValueError as exc:
            assert "line 3" in str(exc)
        else:
            raise AssertionError("truncated token stream reused")
    assert bad not in lexer._recent
    with patch.object(lexer, "_TOKEN_LIMIT", 150):
        for i in range(20):
            list(lexer.tokens(large+str(i)))
        assert lexer._count <= 150
    # Multiple consumers alternate between the input and rewritten script.
    # Neither may force a full rescan or substitute the other revision.
    script = "int gv_x;\n" * 100_000
    variants = [script + "int " + name + ";" for name in ("alpha", "beta")]
    for item in variants:
        assert sum(1 for _ in lexer.tokens(item)) == 300_003
    with patch.object(lexer, "_scan", side_effect=AssertionError):
        assert [list(lexer.tokens(item))[-2].text for item in variants] == ["alpha", "beta"]
    assert lexer._count <= lexer._TOKEN_LIMIT
    file = Path(folder) / "Triggers"
    body = f'<TriggerData><Library Id="{embed.LIB}"><A>é</A></Library></TriggerData>'
    file.write_text(body, encoding="utf-8")
    initial = embed._library(file)
    with patch.object(embed.ET, "fromstring", side_effect=AssertionError):
        assert embed._library(file) == initial
    file.write_text(body.replace("é","new"), encoding="utf-8")
    assert "new" in embed._library(file)
    file.write_text("<TriggerData/>", encoding="utf-8")
    try:
        embed._library(file)
    except ValueError as exc:
        assert "Incomplete" in str(exc)
    else:
        raise AssertionError("stale library")
print("PASS immutable tokens, early exit, diagnostics, eviction and independent library invalidation")
