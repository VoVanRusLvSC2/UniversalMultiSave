"""Cross-check worker identity and both halves of local dialog frame I/O."""
from .widget_factory import _wait_bodies


def verify_wait_windows(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("WaitWindow49\t")]
    sites = sum(t.text == "UMSW49_TagWindow" for t in stream)
    if not entries and not sites:
        return 0
    owners = {"UMSW_Run" + entry[1] for entry in entries}
    if not entries or len(entries) != len(owners) or sites != len(entries) + 1:
        raise ValueError("Incomplete wait window inventory")
    bodies = _wait_bodies(stream, ends, owners | {"UMSW_Fields", "UMSW_Validate"})
    for _, owner, local, cell, a, b in entries:
        worker = bodies.get("UMSW_Run" + owner, "")
        keys = f'"{a}","{b}"'
        branch = f"if(uwOwner[i]=={owner}){{"
        field = cell.removeprefix("uwData")
        required = (
            (worker, f"{local}=DialogLastCreated();UMSW49_TagWindow({local},{owner});"),
            (worker, f"{local}={cell}[uwSlot];"),
            (bodies.get("UMSW_Fields", ""), branch + f"UMSW49_SaveWindow(k,{cell}[i],{owner},{keys});"),
            (bodies.get("UMSW_Fields", ""), branch + f"{cell}[i]=UMSW49_Window({owner},{keys});"),
            (bodies.get("UMSW_Validate", ""), f'owner=={owner}&&!UMSW49_CheckWindow(k+"{field}",{keys})'),
        )
        if (a == b or f"{cell}[uwSlot]={local};" not in worker
                or any(body.count(fragment) != 1 for body, fragment in required)
                or any(worker.count(f'UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())') != 1
                       for key in (a, b))):
            raise ValueError("Incomplete wait window binding " + owner)
    return len(entries)
