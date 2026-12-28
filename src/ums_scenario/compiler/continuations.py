"""Keep UI and profile rewrites editable between native lowering and emission."""

from ..analysis.call_graph import current_effects
from .entry import bank_barriers
from .locals import FrameStores


class WaitTree(list):
    """The UI passes may insert statements, but cannot renumber waits."""

    def __init__(self, rows, movies):
        super().__init__()
        self.movies = movies
        self.sites = {}
        parents = [(len(rows), self)]
        for i, (key, label, args) in enumerate(rows):
            while parents[-1][0] == i:
                parents.pop()
            nodes = parents[-1][1]
            if args:
                self.sites[key] = label
                body = args[0] if label == "game" else (
                    ("audio", args) if label == "audio" else (label, *args))
                nodes.append((key, body))
            elif key:
                children = []
                nodes.append((label, children))
                parents.append((key, children))
            else:
                nodes.append(label)


def wait_tree(body, sleep_lines=None, bank_lines=None):
    rows, count, sleeps, banks, movies = current_effects().wait_tree(body, bank_barriers(body))
    if sleep_lines is not None:
        sleep_lines.update(sleeps)
    if bank_lines is not None:
        bank_lines.update(banks)
    return WaitTree(rows, movies), count


def special_sites(nodes, kinds):
    return (pc for pc, tag in nodes.sites.items() if tag in kinds)


def _rows(nodes):
    """Recompute subtree boundaries after UI statement insertion."""
    rows = []
    stack = [(None, iter(nodes))]
    while stack:
        index, items = stack[-1]
        node = next(items, None)
        if node is None:
            stack.pop()
            if index is not None:
                rows[index] = (len(rows), rows[index][1], [])
        elif isinstance(node, str):
            rows.append((0, node, []))
        elif isinstance(node[0], str):
            stack.append((len(rows), iter(node[1])))
            rows.append((0, node[0], []))
        else:
            pc, body = node
            if isinstance(body, str):
                rows.append((pc, "game", [body]))
            else:
                rows.append((pc, body[0], body[1] if body[0] == "audio" else body[1:]))
    return rows


def render_waits(nodes, owner, trigger, fields, indent="    ", live_units=None,
                 loop=False, stores=None, handoffs=None, claims=()):
    stores = stores or FrameStores(owner, {}, 0)
    shared = isinstance(fields, dict)
    storage = ([] if shared else fields, fields if shared else {}, live_units or {})
    controls = ({pc: (entry[0], entry[1]) for pc, entry in (handoffs or {}).items()},
                [(item[0], item[2]) for item in claims])
    return stores.render(_rows(nodes), (owner, trigger, indent, loop), storage, controls)
