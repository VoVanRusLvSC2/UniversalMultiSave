"""Allow identity-free rectangle consumers only with a checked map manifest."""

# These calls consume bounds or maintain their own independent world snapshot.
# Keep the external effects visible in coverage until their own restoration is proven.
SURFACES = frozenset({
    "CameraSetBounds/3/1", "RegionPlayableMapSet/1/0", "TerrainShowRegion/2/0",
    "VisExploreArea/4/1", "VisRevealerCreate/2/1",
})


def mixed_recipe(key, kind, needs, manifest, sources, owner, proven_readers):
    from ..frontend.recovery_ast import index

    ids = tuple(map(int, kind.partition(":")[2].split(",")))
    if not ids or not set(ids).issubset(manifest):
        return None
    root = key.partition(".")[0]
    if any(root in src for i,src in enumerate(sources) if i != owner):
        return None
    consumers = set(needs) & SURFACES
    names = {item.split("/")[0] for item in consumers} | {"RegionRect", "RegionFromId"}
    for src in sources:
        if not any(n in src for n in names):
            continue
        tree = index(src)
        if tree["errors"] or any(f[2] in names for f in tree["functions"]):
            return None
    if not proven_readers(set(needs)-consumers):
        return None
    return (ids, tuple(sorted(consumers)))


def witnessed_recipe(key, kind, needs, manifest, sources, owner, proven_readers):
    """Keep unknown IDs out of the codec and require a constructor witness."""
    values = set(map(int, kind.partition(":")[2].split(",")))
    known = sorted(values.intersection(manifest))
    missing = tuple(sorted(values.difference(manifest)))
    if not known or not missing or "." in key:
        return None
    subset = "MixedRect49:"+",".join(map(str,known))
    proof = mixed_recipe(key,subset,needs,manifest,sources,owner,proven_readers)
    return (*proof,missing) if proof else None
