"""Cross-check the packed prepare/preflight routes against indexed UI plans."""
from collections import defaultdict

from ..presentation import binding_key


def verify_indexed_families(stream, ends, rows):
    plans = {}
    siblings = defaultdict(list)
    for row in rows:
        if not row.startswith("IndexedWidget48\t"):
            continue
        _, path, parent, constructor, dynamic = row.split("\t")
        kind = "Dialog" if parent == "-" else "Control"
        key = '"' + binding_key(path, kind) + '"'
        if key in plans:
            raise ValueError(f"Duplicate indexed UI route for {path}")
        plans[key] = (path, parent, constructor, dynamic.split(","))
        if parent != "-":
            siblings[parent].append(path)
    if not plans:
        return 0
    words = [token.text for token in stream]
    actual = defaultdict(list)
    phases = ("UMS_AutoPrepareFields", "UMS_AutoCheckFields")
    seen = set()
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        start = ends[i+1] + 1
        if words[start] != "{":
            continue
        positions = [j for j in range(start+2, ends[start])
                     if words[j-1] == "=" and words[j].startswith('"A')]
        for pos, stop in zip(positions, positions[1:]+[ends[start]]):
            key = words[pos]
            if key not in plans:
                continue
            path, parent, constructor, dynamic = plans[key]
            if (fn, key) in seen:
                raise ValueError(f"Repeated {fn} for {path}")
            seen.add((fn, key))
            section = "".join(words[pos+1:stop])
            if fn == phases[1]:
                for item, test in (("@offsetX","HasOffsets"), ("@offsetY","HasOffsets"), ("@artwork","HasArtwork")):
                    if item in dynamic and f"!UMSL48_{test}(k)" not in section:
                        raise ValueError(f"Unchecked {item} for {path}")
                continue
            if parent != "-":
                actual[parent].append(path)
                prefix = binding_key(parent, "Dialog")
                stamp = f'UMSL47_Owns("{prefix}"+"_"+IntToString(i0),false,{parent})'
                call = f"{constructor}({parent},"
                if call not in section or stamp not in section.partition(call)[0]:
                    raise ValueError(f"Missing generation guard for {path}")
                if f"UMSL47_ChildLive({path},{parent})" not in section.partition(call)[2]:
                    raise ValueError(f"Missing child check for {path}")
            for item, value in (("@offsetX",'UMS_LoadInt(k+"surfx")'), ("@offsetY",'UMS_LoadInt(k+"surfy")'),
                                ("@artwork","UMSL48_Artwork(k)")):
                if item in dynamic and value not in section:
                    raise ValueError(f"Missing {item} for {path}")
    if actual != siblings or len(seen) != 2 * len(plans):
        raise ValueError("Missing or reordered indexed UI factory")
    return len(plans)
