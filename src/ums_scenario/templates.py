"""Read the Galaxy sources bundled with the map builder."""

import re
from dataclasses import dataclass, field
from functools import cache
from pathlib import Path


@cache
def galaxy(name):
    """Keep the original whitespace used by the editor and the Galaxy emitter."""
    return (Path(__file__).parent / "galaxy" / (name + ".galaxy")).read_text("utf-8")


def bank_numbers(prefix):
    """Emit the same numeric codec into independently bundled adapters."""
    return galaxy("BankNumbers50").replace("@prefix", prefix)


def sound_records(prefix="UMSF50_Sound"):
    # The wait runtime and the field adapter can each be emitted alone.
    return bank_numbers(prefix) + "\n" + galaxy("SoundRecord50").replace("UMSF50_Sound",prefix)


@dataclass
class Lifecycle:
    """Collect per-map callbacks without patching generated Galaxy statements."""

    install: list[str] = field(default_factory=list)
    before_load: list[str] = field(default_factory=list)
    capture: list[str] = field(default_factory=list)
    restore: list[str] = field(default_factory=list)
    continuations: list[str] = field(default_factory=list)

    def bind(self, phase, callback):
        """Subscribe a generated function to a mod phase."""
        self.install.append(f'UMSX_Bind({phase},TriggerCreate("{callback}"));')

    def render(self, template):
        """Reject missing integration points rather than producing a partially wired map."""
        values = {}
        for name, calls in vars(self).items():
            if template.count("$" + name) != 1:
                raise ValueError(f"Expected one lifecycle slot for {name}")
            values[name] = "\n".join("    " + call.strip() for call in calls)
        return re.sub(
            r"\$(install|before_load|capture|restore|continuations)\b",
            lambda match: values[match[1]],
            template,
        )


def datetime_io(value):
    """The epoch zero and an absent date have different Galaxy semantics."""
    save, load = galaxy("DateValue").splitlines()
    return save.replace("@value", value), load.replace("@value", value)
