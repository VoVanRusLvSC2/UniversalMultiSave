"""Cross-check worker identity and both halves of local dialog frame I/O."""
from .packed_tokens import compact_script
from .widget_factory import _wait_bodies


def verify_wait_windows(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("WaitWindow49\t")]
    recipes = [r.split("\t") for r in rows if r.startswith("WindowRecipe49\t")]
    sites = sum(t.text == "UMSW49_TagWindow" for t in stream)
    if not entries and not sites and not recipes:
        return 0
    owners = {"UMSW_Run" + entry[1] for entry in entries}
    if not entries or len(entries) != len(owners) or sites != len(entries) + len(recipes) + 1:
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
    hooks = [token.text for token in stream if token.text.startswith("UMSW49_PrepareWindow")]
    if len(hooks) != len(recipes):
        raise ValueError("Incomplete window factory inventory")
    if recipes:
        verify_window_factories(stream, ends, recipes, entries, bodies)
    return len(entries)


def verify_window_factories(stream, ends, recipes, entries, bodies):
    """The bank must restore the owning surface before its child property pass."""
    compact = compact_script(stream)
    prepare = 'UMSX_Bind(18,TriggerCreate("UMSX_Prepare"));'
    fields = bodies["UMSW_Fields"]
    if compact.count(prepare) != 1:
        raise ValueError("Missing property pass after window reconstruction")
    for _, owner, cell, count in recipes:
        hook = "UMSW49_PrepareWindow" + owner
        marker = f'UMSX_Bind(18,TriggerCreate("{hook}"));'
        factory = _wait_bodies(stream, ends, {hook}).get(hook, "")
        key = cell.removeprefix("uwData")
        if (not any(row[1] == owner and row[3] == cell for row in entries)
                or compact.count(marker) != 1 or compact.index(marker) >= compact.index(prepare)
                or f'UMS_SaveInt(k+"children",UMSW49_Members{owner}({cell}[i]));' not in fields
                or f'!UMSW49_CheckMembers{owner}(k+"{key}")' not in bodies["UMSW_Validate"]
                or f'mask=UMS_LoadInt(key+"{key}children");' not in factory
                or factory.count("UMSL47_DialogDestroy(panel)") != 1
                or factory.count("panel=UMSL47_DialogCreate(") != 1
                or factory.count(f"UMSW49_TagWindow(panel,{owner});") != 1
                or factory.count("child=UMSX_libNtve_gf_CreateDialogItem") != int(count)
                or f"UMSW49_Members{owner}(panel)!=mask" not in factory):
            raise ValueError("Incomplete local window recipe " + owner)
