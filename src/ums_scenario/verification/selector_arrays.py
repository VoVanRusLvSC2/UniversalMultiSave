"""Check the packed selector body against its proven child owners."""
from ..native import core


def verify_selectors(words, ends, rows, built):
    owners = {child for _, _, child, _, native, codec, _ in built
              if native == "c_triggerControlTypeButton" and codec == "Child"}
    core.verify_selectors(words, rows, owners)
