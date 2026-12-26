"""Join a worker's local window to two independently stamped child fields."""
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser


def plan_windows(workers, report, factories=None):
    plans = {}
    result = dict(workers)
    for owner, (name, body, count, widths) in workers.items():
        if not all(token in body for token in ("UMSL47_Claim(", "DialogLastCreated(",
                                                "UMSL47_DialogDestroy(", "uwDataint")):
            continue
        vm, _ = _worker_parser()
        parsed = _parser_input(body)
        payload = vm.get("umsWaitWindow")(parsed)
        if not payload:
            continue
        local, cell, offset, first, second = json.loads(payload)
        # Recovery offsets count UTF-16 code units, including comment trivia.
        pos = len(parsed.encode("utf-16-le")[:2 * offset].decode("utf-16-le"))
        if body[pos - 1:pos] != ";" or not 1 <= int(cell.removeprefix("uwDataint")) <= widths.get("int", 0):
            raise ValueError(f"Bad window frame layout for {name}")
        tag = f" UMSW49_TagWindow({local},{owner});"
        if factories is not None:
            payload = vm.get("umsWindowRecipe")(parsed, local)
            if payload:
                from .window_recipe import emit
                recipe = json.loads(payload)
                factories[owner] = emit(recipe, owner, cell, (first[0], second[0]))
                # A former reference-only frame has no membership mask.
                tag += " // window members 49\n"
                if report is not None:
                    report.append(f"WindowRecipe49\t{owner}\t{cell}\t{len(recipe['children'])}")
        result[owner] = (name, body[:pos] + tag + body[pos:], count, widths)
        plans.setdefault(cell, []).append((owner, first[0], second[0]))
        if report is not None:
            report.append(f"WaitWindow49\t{owner}\t{local}\t{cell}\t{first[0]}\t{second[0]}")
    return result, plans


def window_io(entries, value, save, load, checks, factories):
    field = value.partition("[")[0].removeprefix("uwData")
    for owner, first, second in entries:
        keys = f'"{first}","{second}"'
        checks.append(f'        if (owner=={owner} && !UMSW49_CheckWindow(k+"{field}",{keys})) {{ return false; }}')
        test = f"if (uwOwner[i]=={owner})"
        capture = ""
        if owner in factories:
            capture = f' UMS_SaveInt(k+"children",UMSW49_Members{owner}({value}));'
            checks.append(f'        if (owner=={owner} && !UMSW49_CheckMembers{owner}(k+"{field}")) {{ DataTableSetString(true,"UMS.Block","Invalid local window members "+k); return false; }}')
        save = f"{test} {{ UMSW49_SaveWindow(k,{value},{owner},{keys});{capture} }} else {{ {save} }}"
        load = (f"{test} {{ {value}=UMSW49_Window({owner},{keys}); "
                f'if ({value}<=0) {{ uwOwner[i]=0; DataTableSetString(true,"UMS.VerifyError","Unresolved local window "+k); }}'
                f" }} else {{ {load} }}")
    return save, load
