"""Distinguish a single cross-file startup call from a shared mutable symbol."""

def conflicts(chain, shared, imports):
    """Only the edge directly below InitMap can cross the import boundary."""
    if not chain or chain[-1] != "InitMap":
        return True
    overlap = shared.intersection(chain)
    return bool(overlap and (len(chain) < 2 or overlap != {chain[-2]} or chain[-2] not in imports))
