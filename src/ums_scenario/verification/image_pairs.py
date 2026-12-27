"""Read the paired fields from their exact save, prepare and readback phases."""
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def verify_surfaces(words, packed, phases, pairs):
    if words.count("UMSF50_PairSurface") != 2*len(pairs)+1:
        raise ValueError("Incomplete image pair surfaces")
    source = galaxy("ImagePairSurface50")
    bodies = {"".join(t.text for t in tokens(src)) for src in (source, index_table_names(source))}
    if sum(packed.count(b) for b in bodies)!=1:
        raise ValueError("Changed image pair surface implementation")
    for parent, child in pairs:
        suffix = '+"_"+IntToString(i0)' if "[i0]" in parent else ""
        window = f'k="{binding_key(parent, "Dialog")}"{suffix};'
        image = f'"{binding_key(child, "Control")}"{suffix}'
        checks = (
            ("UMS_AutoSave", f'k={image};', f'if({child}>0){{UMSX_StockPosition47({child});}}'
             f'if({child}>0){{UMSX_Control(k,{child},true);}}'),
            ("UMS_AutoCheckFields", window,
             f'if(!UMSF50_PairSurface(k,{image},0,0,true)){{returnfalse;}}'),
            ("UMS_AutoPrepareFields", f'k={image};', f'if({child}>0){{UMSX_Control(k,{child},false);}}'),
            ("UMS_AutoRestore", window,
             f'if(!UMSF50_PairSurface(k,{image},{parent},{child},false)){{return;}}'),
            ("UMSX_Prepare", f'k={image};', f'UMSX_CheckStock47(k,{child});'),
        )
        for phase, key, guard in checks:
            body = phases.get(phase,"")
            _, found, tail = body.partition(key)
            if not found or tail.partition('k="A')[0].count(guard)!=1:
                raise ValueError(f"Missing image pair {phase} check for {parent}")
