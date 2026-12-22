"""Galaxy Trigger Recovery syntax trees. Only the vendored language tools execute, never map code."""
import json
import re
from functools import lru_cache
from pathlib import Path
from bisect import bisect_left

SDK = Path(__file__).with_name("recovery")


@lru_cache(maxsize=1)
def _bundle():
    # Resolve the fixed MIT language-core modules without filesystem imports in JS.
    chunks = []
    for name in ("types", "utils", "scanner", "parser", "binder", "checker", "printer"):
        code = (SDK / (name + ".js")).read_text(encoding="utf-8-sig")
        # Upstream bundling expanded dot tokens into module paths, even in
        # numeric literal checks and property access printing.
        code = code.replace('"./index.js"', '"."')
        # No editor process, URI access or Node runtime in the frozen application.
        if name == "checker":
            code = code.replace("import * as lsp from 'vscode-languageserver-types';",
                                "const lsp = {DiagnosticTag:{Unnecessary:1}};")
            code = code.replace("import { URI } from 'vscode-uri';",
                                "const URI = {parse:fsPath=>({fsPath})};")
        names = re.findall(r"^export (?:function|var|class) (\w+)", code, re.M)
        code = re.sub(r'^import (.+?) from "\./(\w+)\.js";',
                      lambda m: "const " + m[1].removeprefix("* as ") + " = sdk_" + m[2] + ";", code, flags=re.M)
        code = re.sub("^export ", "", code, flags=re.M)
        chunks.append("const sdk_" + name + "=(()=>{\n" + code + "\nreturn {" + ",".join(names) + "};})();")
    return "\n".join(chunks) + "\n".join(
        (SDK / f"{name}.js").read_text(encoding="utf-8") for name in ("flow","binding","state","tree"))


def _vm(full=False):
    import quickjs
    vm = quickjs.Context()
    vm.set_memory_limit(384 * 1024 * 1024)
    vm.set_max_stack_size(1024 * 1024)
    vm.set_time_limit(90 if full else 35)
    vm.eval(_bundle())
    return vm


@lru_cache(maxsize=1)
def _signatures():
    catalog = json.loads((SDK.parents[1] / "catalog/signatures.json").read_text(encoding="utf8"))
    types = json.loads((SDK.parents[1] / "catalog/sdk_types.json").read_text(encoding="utf8"))
    types["core"].update({name: row.get("sdk") or row["editor97563"] for name,row in catalog.items()
                  if row.get("sdk") or row.get("editor97563")})
    return json.dumps(types)


def _parser_input(source):
    # Recovery handles // trivia. Mask only complete block comments outside strings.
    if "/*" not in source:
        return source
    from ..parser.lexer import TOKEN
    return TOKEN.sub(lambda m: re.sub(r"[^\r\n]", " ", m[0])
                     if m.lastgroup == "comment" and m[0].startswith("/*") else m[0],source)


def analyze_project(files):
    """Bind the entire resolved include set in one isolated Recovery project."""
    if not files:
        return {}
    files = {path:_parser_input(source) for path,source in files.items()}
    vm = _vm(full=True)
    results = json.loads(vm.get("umsProject")(json.dumps(list(files.items())), _signatures()))
    return {path: _ranges(source, tree) for (path,source), tree in zip(files.items(), results, strict=True)}


def parse_tree(source, full=False):
    if full:
        return analyze_project({"input.galaxy":source})["input.galaxy"]
    source = _parser_input(source)
    return _ranges(source, json.loads(_vm().get("umsTree")(source, False)))


def _ranges(source, tree):
    # JS ranges count UTF-16 code units, Python slices count Unicode code points.
    extra = []
    for i, c in enumerate(source):
        if ord(c) > 65535:
            extra.append(i + len(extra) + 1)
    if extra:
        if tree.get("widgets"):
            offsets = tree["widgets"]["late"]
            offsets[:] = [pos - bisect_left(extra, pos) for pos in offsets]
        for record in tree["preambles"]:
            for i in range(4):
                record[i] -= bisect_left(extra, record[i])
        for nodes in (tree['functions'], tree['calls'], tree['nodes']):
            for node in nodes:
                for i in (0, 1):
                    node[i] -= bisect_left(extra, node[i])
    return tree


@lru_cache(maxsize=3)
def index(source):
    return parse_tree(source)


@lru_cache(maxsize=1)
def _worker_parser():
    vm = _vm()
    return vm, vm.get("umsWorkerErrors")


def verify_worker(source):
    """Reject an invalid continuation before replacing the author's callback."""
    vm, parse = _worker_parser()
    errors = json.loads(parse(_parser_input(source)))
    if errors:
        raise ValueError(f"Recovery rejected generated worker: {errors[0]}")


def image_plan(declarations, actions):
    """Select a re-creatable image using AST identity, never a stored engine ID."""
    if "libNtve_gf_CreateDialogItemImage" not in actions or "DialogControlDestroy(" not in actions:
        return None
    vm, _ = _worker_parser()
    source = "bool Probe(){\n" + "\n".join(declarations) + "\n" + actions + "\n}"
    result = vm.get("umsImagePlan")(_parser_input(source))
    return json.loads(result) if result else None
