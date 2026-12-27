"""Reconstruct shared dialog hosts before their existing panel and template passes."""
import hashlib
from ..presentation import binding_key
from ..templates import galaxy
from ..parser.lexer import tokens
from ..source import shape


def layers(actions):
    lines = []
    for name,args in actions:
        if name == "libNtve_gf_CreateDialogItemImage":
            lines.append("imageId=UMSX_"+name+"(windowId,"+",".join(args)+");")
            lines.append("if (imageId<=0) { UMSL47_DialogDestroy(windowId); return false; }")
        elif name == "DialogControlFadeTransparency":
            lines.append("UMSX_"+name+"(imageId,"+",".join(args)+");")
        else:
            raise ValueError(f"Unknown panel decoration {name}")
    return "\n        ".join(lines)


def digest(code):
    return hashlib.sha256("".join(t.text for t in tokens(code)).encode()).hexdigest()


def guard(key, phase):
    issue = "UMS.Block" if phase in (0,1) else "UMS.VerifyError"
    failure = "return false;" if phase in (1,4) else "return;"
    return (f'    if (!UMSP50_Shell{key}({phase})) {{ DataTableSetString(true,"{issue}",'
            f'"Panel host mismatch {key}"); {failure} }}')


def emit(scripts, slots, isolated, conflicts, lines, report, checks, post, rows):
    dimensions = {name:dims for name,t,dims in rows if t=="Dialog"}
    result = {}
    added_cells = False
    reserved = {"phase","key","peer","surface","windowId","aliasId","mode50","imageId","present","owned","linked",
                "seats","slot","recipient","flags","routing","other","visibility","expected"}
    for host,(panel,cell,modal,before,after) in sorted(scripts.panel_shells.items()):
        root = panel.replace("[]","[i0]")
        base, idx = cell[:-1].split("[")
        alias = cell if cell in slots else base+"[i0]"
        if alias != cell:
            dims = dimensions.get(alias)
            if not dims or len(dims)!=1 or not str(dims[0][1]).isdecimal() or int(idx)>=int(dims[0][1]):
                continue
        if ((isolated.get(host)!=host and host not in slots) or root not in slots or slots[root].root_dialog!=host
                or alias not in slots or slots[alias].kind!="Dialog"
                or {host,cell.split("[")[0]} & (reserved | set(conflicts))):
            continue
        key = binding_key(host,"Dialog")
        peer = binding_key(alias,"Dialog") + ("" if alias == cell else "_"+idx)
        from .panel_rows import plan
        facts, waits = getattr(scripts,"panel_rows",{}).get(host, ((), ()))
        grid = plan(facts, host, root, slots, rows) if not {"row50","cell50","root50","shell50"} & set(conflicts) else None
        proof = ""
        reuse = galaxy("PanelReuse50").strip()
        if grid:
            program, children = grid
            if not added_cells:
                lines.append(galaxy("PanelCells50"))
                added_cells = True
            lines.append(program)
            proof = galaxy("PanelRowProof50").strip()
            reuse = galaxy("PanelRefresh50").strip()
            dependencies = ",".join(fn+":"+local for fn,local in waits) or "-"
            report.append(f"PanelRows50\tControl\t{root}\t{','.join(children)}\t{dependencies}\t{digest(program)}")
        code = (galaxy("PanelShell50").replace("// @rowProof",proof).replace("// @reuse",reuse)
                .replace("@key",key).replace("@peer",peer)
                .replace("@alias",cell).replace("@host",host).replace("@modal",modal)
                .replace("// @before", layers(before)).replace("// @after", layers(after)))
        lines.append(code)
        checks.append(guard(key,1))
        post.append(guard(key,4))
        result[key] = (digest(code), digest(program), digest(galaxy("PanelCells50"))) if grid else digest(code)
        report.append(f"PanelShell50\tDialog\t{host}\t{cell}\t{root}\t{digest(code)}")
    return result
