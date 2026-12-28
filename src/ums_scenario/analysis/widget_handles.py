"""Typed UI handles for one Recovery tree after applying its escape policy."""
from ..parser.lexer import tokens
from .globals import extent


def _integer_leaves(tree, candidates):
    """Resolve a typed scalar or terminal array without crossing an escaped record."""
    state = tree["state"]
    globals_ = {name:(kind,dims) for name,kind,dims,_ in state["globals"]}
    members = {(kind,field):(t,dims) for kind,fields in state["records"]
               for field,t,dims,_ in fields}
    unsafe = set(tree["widgets"]["unsafeScalar"]) | set(tree["widgets"]["invalidWrites"])
    whole = set(tree.get("wholeRecords", ()))
    for path in sorted(candidates):
        leaf = path.removesuffix("[]").removesuffix("[]")
        if "[" in leaf or path in unsafe or leaf in unsafe:
            continue
        root, *parts = leaf.split(".")
        # wholeRecords includes indexed global reads. It signals escape
        # only when walking through a record, never for a plain int array.
        if root in unsafe or (parts and root in whole):
            continue
        kind,dims = globals_.get(root,(None,()))
        prefix = root
        for member in parts:
            if dims or prefix in unsafe or kind is None:
                break
            kind,dims = members.get((kind,member),(None,()))
            prefix += "." + member
        else:
            if kind == "int":
                yield path,dims


def handle_dimensions(tree, candidates):
    """Resolve each size expression once per tree, retaining unknown axes as zero.

    Scalar () and unknown-length array (0,) must remain distinct. The same
    expression can refer to different constants in another include.
    """
    constants = {n: int(v) for n, v in tree["intConstants"]
                 if v.isascii() and v.isdecimal() and len(v) < 10}
    sizes = {}

    def axis(expr):
        if expr not in sizes:
            sizes[expr] = extent([t.text for t in tokens(expr)], constants) or 0
        return sizes[expr]

    return {path: tuple(map(axis, dims)) for path, dims in _integer_leaves(tree, candidates)}


def record_handles(leaves):
    return [path for path, dims in leaves if "." in path and not dims and "[" not in path]


def map_records(tree, candidates):
    # The map only needs scalar names. Avoid evaluating unrelated array bounds.
    return record_handles(_integer_leaves(tree, candidates))
