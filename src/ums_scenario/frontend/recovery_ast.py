"""Galaxy Trigger Recovery syntax trees. Only the vendored parser executes, never map code."""
import json
import re
from functools import lru_cache
from pathlib import Path
from bisect import bisect_left

SDK = Path(__file__).with_name("recovery")


@lru_cache(maxsize=1)
def _bundle():
    # Resolve the four fixed MIT language-core modules without filesystem imports in JS.
    chunks = []
    for name in ("types", "utils", "scanner", "parser"):
        code = (SDK / (name + ".js")).read_text(encoding="utf-8-sig")
        names = re.findall(r"^export (?:function|var|class) (\w+)", code, re.M)
        code = re.sub(r'^import (.+?) from "\./(\w+)\.js";',
                      lambda m: "const " + m[1].removeprefix("* as ") + " = sdk_" + m[2] + ";", code, flags=re.M)
        code = re.sub("^export ", "", code, flags=re.M)
        chunks.append("const sdk_" + name + "=(()=>{\n" + code + "\nreturn {" + ",".join(names) + "};})();")
    return "\n".join(chunks) + (SDK / "tree.js").read_text(encoding="utf-8")


def parse_tree(source, full=False):
    import quickjs
    vm = quickjs.Context()
    vm.set_memory_limit(384 * 1024 * 1024)
    vm.set_max_stack_size(1024 * 1024)
    vm.set_time_limit(35)
    vm.eval(_bundle())
    tree = json.loads(vm.get("umsTree")(source, full))
    # JS ranges count UTF-16 code units, Python slices count Unicode code points.
    extra = []
    for i, c in enumerate(source):
        if ord(c) > 65535:
            extra.append(i + len(extra) + 1)
    if extra:
        for nodes in (tree['functions'], tree['calls'], tree['nodes']):
            for node in nodes:
                for i in (0, 1):
                    node[i] -= bisect_left(extra, node[i])
    return tree


@lru_cache(maxsize=3)
def index(source):
    return parse_tree(source)
