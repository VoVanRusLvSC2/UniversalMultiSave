"""Cross-check native panel certificates against the packed restore phases."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def plans(rows):
    counts = Counter(rows)
    claims = {}
    supported = []
    for row in rows:
        if row.startswith("Supported\tControl\t") and any(
                title in row for title in ("\tFixed native panel under ", "\tStartup panel under ")):
            supported.append(row.split("\t")[2])
        if row.startswith("StartupPanel51\t"):
            _, kind, field, owner, root = row.split("\t")
            # The fixed slot must be in the startup roster. Its parent array
            # has a presence proof instead of a scalar FixedWindow49 recipe.
            slot = re.fullmatch(r"(.+)\[(0|[1-9]\d*)\]", owner)
            masks = [r.split("\t")[3] for r in rows
                     if r.startswith(f"StartupPresence50\tDialog\t{root}\t")]
            required = (f"LiveOwnerCheck\tControl\t{field}\t{owner}",
                        f"StockPosition\tControl\t{field}", f"StartupRoot50\tDialog\t{root}")
            links = (f"Supported\tDialog\t{root}\tPersistent startup dialog, ",
                     f"Supported\tControl\t{field}\tStartup panel under {owner}. ")
            if (kind != "Control" or field in claims or "[" in field or not slot or
                    root != slot[1]+"[i0]" or len(masks) != 1 or
                    not re.fullmatch(r"\(\(i0==\d+\)(?: \|\| \(i0==\d+\))*\)", masks[0]) or
                    f"(i0=={slot[2]})" not in masks[0] or
                    any(counts[key] != 1 for key in required) or
                    any(sum(r.startswith(prefix) for r in rows) != 1 for prefix in links)):
                raise ValueError(f"Invalid startup panel dependency for {field}")
            claims[field] = owner
            continue
        if not row.startswith("NativePanel50\t"):
            continue
        _, field, owner, maker, callback, trigger, writes = row.split("\t")
        required = (f"LiveOwnerCheck\tControl\t{field}\t{owner}", f"StockPosition\tControl\t{field}")
        links = (f"FixedWindow49\tDialog\t{owner}\t",
                 f"Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit.",
                 f"Supported\tControl\t{field}\tFixed native panel under {owner}. ")
        if (field in claims or not maker or not writes.isdecimal() or
                any(counts[key] != 1 for key in required) or
                any(sum(r.startswith(prefix) for r in rows) != 1 for prefix in links)):
            raise ValueError(f"Invalid native panel dependency for {field}")
        claims[field] = owner
    if sorted(supported) != sorted(claims):
        raise ValueError("Missing or repeated native panel certificate")
    return claims


def verify(claims, words, bodies, require):
    probe = "UMSF50_NativePanel"
    require(galaxy("NativePanel50"), probe, journal=True)
    lo, hi = bodies["UMSX_Prepare"]
    restored = words.index("UMSX_EndLayout", lo, hi), hi
    for field in claims:
        key = binding_key(field, "Control")
        call = f'{probe}("{key}",{field},"",'
        require(f'if (!{call}0)) {{ return; }} if ({field}>0) {{ UMSX_StockPosition47({field}); }} '
                f'if ({field}>0) {{ UMSX_Control(k,{field},true); }}', probe, bodies["UMS_AutoSave"])
        require(f'if (!{call}1)) {{ return false; }}', probe, bodies["UMS_AutoCheckFields"])
        require(f'if (!{call}2)) {{ return false; }}', probe, restored)
