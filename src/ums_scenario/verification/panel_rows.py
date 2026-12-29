"""Cross-check a compiled XML row against its membership and both payload passes."""
from ..native import core

digest = core.panel_digest
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_rows(rows, shells, locations, stream, ends, packed):
    grids = [row.split("\t") for row in rows if row.startswith("PanelRows50\t")]
    starts = {word.text:i for i,word in enumerate(stream)
              if word.text.startswith("UMSP50_Rows") and stream[i-1].text=="bool"}
    if len(starts)!=len(grids):
        raise ValueError("Missing or unexpected row inventory")
    if not grids:
        if any("\tClosed template row." in r for r in rows):
            raise ValueError("Unreported template row support")
        return
    runtime = "".join(t.text for t in tokens(galaxy("PanelCells50")))
    if packed.count(runtime)!=1:
        raise ValueError("Changed template row checks")
    hosts = {root:host for _,_,host,_,root,_ in shells}
    workers = {tuple(row.split("\t")[2:4]) for row in rows if row.startswith("WaitControl48\t")}
    covered = {row.split("\t")[2] for row in rows if row.startswith("Supported\tControl\t")
               and "\tClosed template row." in row}
    seen = set()
    for _,kind,root,children,waits,stamp in grids:
        host = hosts.get(root)
        paths = children.split(",")
        if (kind!="Control" or not host or root not in locations or root in seen or
                paths!=sorted(locations[root],key=locations[root].get)):
            raise ValueError("Misbound template row "+root)
        seen.update((root,*paths))
        if waits!="-" and any(tuple(item.split(":")) not in workers for item in waits.split(",")):
            raise ValueError("Missing template row frame "+root)
        key = binding_key(host,"Dialog")
        name = "UMSP50_Rows"+key
        if name not in starts:
            raise ValueError("Missing row helper "+root)
        i = starts[name]
        program = "".join(t.text for t in stream[i-1:ends[ends[i+1]+1]+1])
        # Preserve whitespace between adjacent tokens when re-lexing the digest.
        actual = " ".join(t.text for t in stream[i-1:ends[ends[i+1]+1]+1])
        if (digest(actual)!=stamp or packed.count(name+"(")!=2 or
                packed.count("!"+name+"(phase)")!=1 or
                any(binding_key(path,"Control") not in program for path in (root,*paths))):
            raise ValueError("Incomplete template row transfer "+root)
    if covered!=seen:
        raise ValueError("Incomplete template row capability report")
