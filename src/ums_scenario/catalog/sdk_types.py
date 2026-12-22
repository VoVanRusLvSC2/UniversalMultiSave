"""Generate type-only metadata from a local TriggerLibs directory. Run as a module."""
from pathlib import Path
import json
import sys
from ..frontend.recovery_ast import _vm


def generate(folder):
    extract = _vm().eval("""(text,name)=>{
        const file=new sdk_parser.Parser().parseFile(name,text);
        if (file.parseDiagnostics.length) throw Error("Cannot parse "+name);
        const printer=new sdk_printer.Printer(), rows=[];
        for (const n of file.statements) {
            if (!n.name || !n.type) continue;
            const key=n.name.name;
            const type=printer.printNode(n.type);
            const kind=sdk_utils.getKindName(n.kind);
            if (kind==='FunctionDeclaration' && !n.modifiers.some(m=>sdk_utils.getKindName(m.kind)==='StaticKeyword')) {
                rows.push([key,[type,...n.parameters.map(p=>printer.printNode(p.type))]]);
            } else if (kind==='VariableDeclaration' &&
                      n.modifiers.some(m=>sdk_utils.getKindName(m.kind)==='ConstKeyword')) {
                rows.push([key,type]);
            }
        }
        return JSON.stringify(rows);
    }""")
    def declarations(paths):
        types = {}
        for file in paths:
            for name,value in json.loads(extract(file.read_text('utf-8-sig'),file.name)):
                if types.setdefault(name,value) != value:
                    raise ValueError(f"Conflicting SDK type for {name}")
        return types

    main = ('natives.galaxy','ai.galaxy','baseai.galaxy','nativelib_h.galaxy','nativelib.galaxy')
    builtins = declarations([*(folder/f for f in main), *sorted((folder/'gamedata').glob('*.galaxy'))])
    natives = json.loads(Path(__file__).with_name('signatures.json').read_text('utf-8'))
    for name in natives:
        builtins.pop(name, None)
    liberty = folder.parents[2]/'liberty.sc2mod/base.sc2data/triggerlibs'
    return {"core":builtins,"triggerlibs/libertylib":declarations(
        [liberty/"libertylib_h.galaxy", liberty/"libertylib.galaxy"])}


if __name__ == "__main__":
    result = generate(Path(sys.argv[1]))
    with Path(__file__).with_suffix('.json').open('w',encoding='utf-8',newline='\n') as out:
        json.dump(result, out, sort_keys=True, indent=1)
        out.write("\n")
    print({name:len(entries) for name,entries in result.items()})
