"""Source views local to a single staged map inspection."""
from functools import cached_property

from ..parser.lexer import tokens
from .packed_tokens import PackedTokens


class ArchiveScripts:
    """Keep the physical components distinct from the assembled game script.

    Some checks must visit every include, even if two have identical text.
    Reuse tokens only for the exact assembled text. Never accept a stream
    from another archive, even if the script path or title is identical.
    """

    def __init__(self, root, game):
        self.root = root
        self.game = game

    @cached_property
    def _components(self):
        parts = []
        main = self.root / "MapScript.galaxy"
        for path in self.root.rglob("*"):
            if path.suffix.lower()!=".galaxy" or not path.is_file():
                continue
            text = path.read_text(encoding="utf-8-sig", errors="replace")
            parts.append(self.game if path==main and text==self.game else text)
        return tuple(parts)

    def __iter__(self):
        return iter(self._components)

    @cached_property
    def _game_tokens(self):
        return PackedTokens(tokens(self.game))

    def tokens_for(self, source):
        if source is self.game:
            return self._game_tokens
        return tuple(tokens(source))


def component_tokens(sources, text):
    if isinstance(sources, ArchiveScripts):
        return sources.tokens_for(text)
    return tuple(tokens(text))
