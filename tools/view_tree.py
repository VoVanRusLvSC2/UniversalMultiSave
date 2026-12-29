"""Build an offline, read-only Galaxy AST viewer from a local source file."""
import argparse
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.frontend.recovery_ast import parse_tree

import json

# Developer single-file mode uses the exact same markup as the native wizard.
def write_tree(output, documents):
    template = Path(__file__).resolve().parents[1] / "rust/map/src/tree.html"
    data = json.dumps(documents, ensure_ascii=False, separators=(",", ":"))
    with output.open("x", encoding="utf-8") as out:
        out.write(template.read_text("utf-8").replace("PAYLOAD", data.replace("<", r"\u003c")))

if __name__ == "__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source",type=Path)
    cli.add_argument("output",type=Path)
    args=cli.parse_args()
    text=args.source.read_text("utf-8-sig")
    tree=parse_tree(text,full=True)
    write_tree(args.output,[dict(file=args.source.name,text=text,tree=tree)])
    print(len(tree["functions"]),len(tree["calls"]),len(tree["nodes"]),len(tree["errors"]))
