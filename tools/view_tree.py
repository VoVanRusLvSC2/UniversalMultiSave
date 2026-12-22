"""Build an offline, read-only Galaxy AST viewer from a local source file."""
import argparse
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.frontend.recovery_ast import parse_tree

from wizard.tree_view import write_tree

if __name__ == "__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source",type=Path)
    cli.add_argument("output",type=Path)
    args=cli.parse_args()
    text=args.source.read_text("utf-8-sig")
    tree=parse_tree(text,full=True)
    write_tree(args.output,[dict(file=args.source.name,text=text,tree=tree)])
    print(len(tree["functions"]),len(tree["calls"]),len(tree["nodes"]),len(tree["errors"]))
