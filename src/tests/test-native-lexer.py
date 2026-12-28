"""Differential checks against the source-only scanner during the Rust port."""
from itertools import zip_longest
import os
import random

from ums_scenario.parser import lexer


def observed(fn, source):
    try:
        for t in fn(source):
            yield t.kind, t.text, t.start, t.end, t.line
    except ValueError as error:
        yield ("error", str(error))


def delimiters(fn, tokens):
    try:
        return list(fn(tokens).items())
    except ValueError as error:
        return str(error)


def compare(source):
    for before, after in zip_longest(observed(lexer._python_scan, source),
                                    observed(lexer._scan, source)):
        assert before == after, (source, before, after)
    try:
        originals = list(lexer._python_scan(source))
    except ValueError:
        return
    actual = list(lexer._scan(source))
    assert delimiters(lexer._python_pairs, originals) == delimiters(lexer.pairs, actual), source
    assert actual == list(lexer._scan(source))


def test_native():
    if lexer._scan is lexer._python_scan:
        assert os.getenv("UMS_REQUIRE_RUST") != "1"
        print("SKIP native scanner is not installed")
        return
    for script in ('/*/', '/* */ "', 'int x;\r\n/*\n', '"abc\\\n"', 'int g___2;\x1cvoid',
                   '// 漢字 {"\r\nxЧ_42 = "👩‍🚀";', '"foo\nbar"\n{', 'a(/*{*/ [)]:',
                   '[]; /* end */\x00', 'tΘ2.09=٥.٤; // test', 'F(a[0], G(x));'):
        compare(script)
    rng = random.Random(1817)
    parts = ('\r\n', '\t', 'α', '0', 'a', '._', '\\', '"', '//', '/*', '*/', '!', '==',
             '&&', '>=', '😀', '42.', ')', '(', '[', '}', 'AЖ', '中文', 'a³', ' ', '\n')
    for _ in range(1000):
        compare(''.join(rng.choices(parts, k=40)))
    from unittest.mock import patch
    from ums_scenario.frontend.recovery_ast import _binding_chunks, _parser_input
    from ums_scenario.source import clean

    def views(script):
        return clean(script), _parser_input(script), list(_binding_chunks(script, limit=9))

    for script in ('struct S { int member; };\nvoid f(){a("😀");}\n',
                   '/*界\r\n*/ string s="/*"; // Ctrl\nint y;',
                   '/* unterminated', 'string broken="abc;'):
        current = views(script)
        with patch("ums_scenario.native.core", None), patch("ums_scenario.source.core", None):
            assert current == views(script)
    print("PASS native token spans, lines, errors, lazy suffixes and delimiter order")


if __name__ == "__main__":
    test_native()
