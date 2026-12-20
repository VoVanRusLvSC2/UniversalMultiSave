"""Audit installed Galaxy declarations against the parser and a built UMS module.

Usage: python audit-actions.py CASC_DIR OUTPUT --talv natives_missing.galaxy
Optional --map points at the original MapScript.galaxy and --expanded at its result.
Never execute map code, issue native orders or count mere use as restoration.
"""

import argparse
import csv
import hashlib
import html
import json
import re
import xml.etree.ElementTree as ET
from collections import Counter, defaultdict
from pathlib import Path

from ums_scenario.analysis.call_graph import NATIVE_WAITS, functions, suspending
from ums_scenario.analysis.library_effects import LIBRARY_WAITS
from ums_scenario.presentation import OBSERVERS, observe_actions
from ums_scenario.source import clean

BASE = Path(__file__).resolve().parent
MODULE = BASE / "UniversalMultiSave.SC2Mod/Base.SC2Data/LibA55E0401.galaxy"
NATIVE = re.compile(r"\bnative\s+(\w+)\s+(\w+)\s*\(([^)]*)\)\s*;")
RESTORE = re.compile(
    r"UMS_Auto(?:PrepareFields|Restore)|UMSR_(?:Stage|Load\w+|Rebind)|UMSX_Repaint"
)
OWN = ("UMS", "ums_", "libA55E0401_")


def read(path):
    return path.read_text("utf-8-sig")


def entries(paths, root):
    """Keep provenance even when the game repeats a declaration across dependencies."""
    seen, signatures = defaultdict(list), defaultdict(set)
    for path in paths:
        body = clean(read(path))
        key = path.relative_to(root).as_posix() if root else path.name
        found = list(NATIVE.finditer(body))
        if len(found) != len(re.findall(r"\bnative\b", body)):
            raise ValueError(f"Unparsed native declaration in {path}")
        for m in found:
            result, name, args = m.groups()
            types = tuple(a.split()[0] for a in args.split(",") if a.strip())
            signatures[name].add((result, types))
            seen[name].append(key + ":" + str(body.count("\n", 0, m.start()) + 1))
    return seen, signatures


def probes(signatures):
    """Exercise the production call graph on every signature without running a native."""
    observed = {}
    for name in sorted(signatures):
        for result, types in sorted(signatures[name]):
            args = ",".join(f"gv_x{i}" for i in range(len(types)))
            call = f"{name}({args});\n"
            code = (
                f'void Example() {{ /* {call.strip()} */ string s="{name}()";\n{call}}}'
            )
            (fn,) = functions(code)
            if fn.calls != [(name, 2)]:
                raise ValueError(f"Bad call recognition for {name}: {fn.calls}")
            replacement = observe_actions(call, {}, {}, {}, vision=True)
            observed[name] = (
                replacement.strip() if replacement != call else "",
                bool(fn.waits),
            )
    return observed


def indexed(defs):
    """Group real call sites by callee, excluding declarations and text literals."""
    locations = defaultdict(list)
    for fn in defs:
        for name, line in fn.calls:
            locations[name].append(f"{fn.name}@{line}")
    return locations


def action_form(node):
    """Distinguish editor constructs by metadata, without inventing native functions."""
    for tag, form in (
        ("Disabled", "Disabled"),
        ("Template", "Template"),
        ("ScriptCode", "Inline"),
        ("FlagCustomScript", "CustomScript"),
        ("FlagCustomAI", "CustomAI"),
        ("FlagSubFunctions", "ControlFlow"),
    ):
        if node.find(tag) is not None:
            return form
    if node.find("FunctionCall") is None:
        return "EditorDirective"
    return "unresolved"


def gui_rows(libraries, root, names, definitions, arities):
    """Count editor IDs independently from native names. Retain unresolved macros."""
    rows, titles, forms = {}, {}, {}
    for path in libraries:
        titles.update(gui_names(path, root))
        tree = ET.parse(path)
        key = tree.find("Standard").get("Id")
        for f in tree.findall('./Element[@Type="FunctionDef"]'):
            uid = f.get("Id")
            label = f.findtext("Identifier", "")
            native = f.find("FlagNative") is not None
            symbol = ""
            if label:
                expected = (
                    label
                    if native or f.find("FlagNoScriptPrefix") is not None
                    else f"lib{key}_gf_{label}"
                )
                if expected in names or expected in definitions:
                    symbol = expected
            if not symbol and f.find("FlagAction") is not None:
                form = action_form(f)
                title = titles.get(f"{key}_{uid}", "")
                identifier = label or re.sub(r"[^a-zA-Z0-9_]", "", title)
                prefix = (
                    "" if f.find("FlagNoScriptPrefix") is not None else f"lib{key}_gf_"
                )
                guess = prefix + identifier
                if (
                    identifier
                    and form in {"unresolved", "EditorDirective"}
                    and guess in definitions
                    and arities[guess] == {len(f.findall("Parameter"))}
                ):
                    symbol = guess
                    form = "InferredGalaxy"
                forms[key, uid] = form
            flags = [node.tag[4:] for node in f if node.tag.startswith("Flag")]
            value = (key, uid, label, ",".join(flags), symbol)
            if (key, uid) in rows and value != rows[key, uid][0]:
                raise ValueError(f"Conflicting GUI definitions for {key}/{uid}")
            rows.setdefault((key, uid), (value, []))[1].append(
                path.relative_to(root).as_posix()
            )
    return rows, titles, forms


def path_to_wait(defs, blocked):
    """Return one shortest possible named path, with no inference about branch values."""
    paths, parents = {}, defaultdict(set)
    for fn in defs:
        if fn.waits:
            paths[fn.name] = (fn.name, fn.waits[0][0])
        for name, _ in fn.calls:
            parents[name].add(fn.name)
    queue = sorted(paths)
    for name in queue:
        for parent in sorted(parents[name] - paths.keys()):
            paths[parent] = (parent, *paths[name])
            queue.append(parent)
    if paths.keys() != blocked:
        raise ValueError("Inconsistent library call graph")
    return paths


def save_table(folder, filename, header, rows):
    """Export a spreadsheet-friendly table, with a consistent column count."""
    with (folder / filename).open("w", encoding="utf-8-sig", newline="") as out:
        writer = csv.writer(out, delimiter=";")
        writer.writerow(header)
        for row in rows:
            if len(row) != len(header):
                raise ValueError(filename)
            writer.writerow(row)


def gui_names(path, root):
    """Use installed English titles only as extra labels. Do not infer executable names."""
    package = path.relative_to(root).as_posix().split("/base.sc2data/")[0]
    strings = root / package / "enus.sc2data/localizeddata/triggerstrings.txt"
    if not strings.exists():
        return {}
    return dict(re.findall(r"(?m)^FunctionDef/Name/lib_(\w+)=(.*)$", read(strings)))


def map_ids(path):
    if not path or not path.with_name("Triggers").exists():
        return Counter()
    root = ET.parse(path.with_name("Triggers"))
    owners = [root.getroot()] + [
        x for x in root.findall("Library") if x.get("Id") != "A55E0401"
    ]
    local = {
        (owner.get("Id", "Map"), f.get("Id")): f.find("FlagAction") is not None
        for owner in owners
        for f in owner.findall("./Element[@Type='FunctionDef']")
    }
    return Counter(
        (node.get("Library", owner.get("Id", "Map")), node.get("Id"))
        for owner in owners
        for node in owner.findall("./Element[@Type='FunctionCall']/FunctionDef")
        if node.get("Library") != "A55E0401"
    ), local


def export_html(folder, stats, rows, gui, names, aliases, sites):
    """Write a standalone local report. User-entered text is only used for filtering."""
    groups = [
        [
            "Galaxy",
            [
                "Имя",
                "Источник",
                "Действия GUI",
                "Мод",
                "Карта",
                "Загрузка¹",
                "Адаптер²",
                "Пауза",
                "Проба",
            ],
            [[r[0], r[1], r[3], *r[4:10]] for r in rows],
        ],
        [
            "GUI",
            [
                "Библиотека",
                "ID",
                "Название",
                "Тип",
                "Символ",
                "Мод",
                "Карта",
                "Возможное ожидание",
                "XML карты",
            ],
            [
                [r[0], r[1], r[9] or r[2], r[3], r[4], r[5], r[6], r[7], r[10]]
                for r in gui
            ],
        ],
        [
            "Библиотеки",
            ["Символ", "Действия GUI", "Мод", "Карта", "Возможный путь к ожиданию"],
            [
                [n, ", ".join(sorted(aliases.get(n, ()))), m, g, " → ".join(wait)]
                for n, (m, g, wait) in sorted(names.items())
            ],
        ],
        [
            "Карта",
            [
                "Функция",
                "Строки исходной карты",
                "Вызовы в моде",
                "Функции загрузки¹",
                "Команды адаптера²",
            ],
            sites,
        ],
    ]
    doc = """<!doctype html><html lang="ru"><meta charset="utf-8">
<title>UMS · Проверка Galaxy</title><style>
*{box-sizing:border-box}body{margin:0 auto;padding:24px;color:#162c39;background:#f6f9fa;font:15px/1.5 system-ui}
main{max-width:1600px;margin:auto}h1{font-size:26px;margin:6px 0}p{margin:5px 0;max-width:1100px}
header{color:#056761;font-weight:650}nav{display:flex;flex-wrap:wrap;gap:8px;margin:20px 0 12px;align-items:center}
select,input,button{padding:9px 14px;border:1px solid #b1c6cd;border-radius:6px;background:white;font:inherit}
input{width:min(390px,100%)}button{cursor:pointer}button:disabled{opacity:.5}
article{overflow:auto;max-height:62vh;border:1px solid #cedce2;border-radius:8px;background:white}
table{width:100%;border-collapse:collapse;font:13px/1.45 Consolas,monospace}
td,th{padding:8px 12px;text-align:left;border-bottom:1px solid #dfe8eb;max-width:36em;overflow-wrap:anywhere;min-width:5em}
th{font:600 14px system-ui;position:sticky;top:0;background:#133e48;color:white}
td:first-child{min-width:17em;color:#006661;font-weight:bold}tr:hover{background:#e2f5ee}
small{display:block;color:#365162;margin:10px 0;font-size:14px}
</style><main><header>UNIVERSAL MULTI SAVE · АУДИТ ИСХОДНОГО КОДА</header>
<h1>Galaxy и действия редактора</h1>
<p>COUNTS</p>
<p>Числа означают места вызова в исходном коде. Они не показывают, сколько раз сработал триггер или удалось ли восстановить результат. Ноль означает отсутствие прямого вызова в проверенной выборке.</p>
<nav><select id="group"></select><input id="query" placeholder="Поиск по имени, ID или библиотеке">
<label><input type="checkbox" id="used" style="width:auto"> Только карта (GUI по XML)</label>
<label><input type="checkbox" id="acts" style="width:auto"> Действия GUI</label>
<button id="prev">Назад</button><button id="next">Далее</button><b id="total"></b></nav>
<article><table><thead></thead><tbody></tbody></table></article>
<small>¹ Прямые вызовы в UMS_AutoRestore, UMS_AutoPrepareFields, UMSR_Stage, UMSR_Load*, UMSR_Rebind и UMSX_Repaint. В 0.31 масштаб и высоту обрабатывает UMSX_UnitVisualIO, скины и режим экрана возвращают UMSX_AudienceIO и UMSX_ReleaseModes, туман восстанавливает GuiFogIO, привязки контролов применяет UMSX_Layout. Эти функции находятся за пределами выборки прямых вызовов.</small>
<small>² Вызовы известных адаптеров в подготовленном скрипте включают вспомогательные функции. Числа могут превышать количество исходных вызовов. Проба показывает преобразование изолированного вызова с условными аргументами.</small>
<small>GUI учитывает ID функций, включая макросы и внутренние действия. «XML карты» включает ссылки из неактивных узлов. Названия Talv вынесены отдельно от объявлений игры. Путь ожидания статический, возможны условные ветки и различные зависимости.</small>
</main><script>
const data=DATASET, el=id=>document.getElementById(id);
let page=0, size=80;
data.forEach(([name],i)=>el("group").add(new Option(name,i)));
function render(){
 const i=+el("group").value, [,header,rows]=data[i], q=el("query").value.toLowerCase().trim();
 const show=rows.filter(r=>(!el("used").checked || i===3 || +r[[4,8,3][i]]) &&
 (!el("acts").checked || (i===1?r[3].split(",").includes("Action"):r[[2,0,1][i]])) &&
 (!q || r.join(" ").toLowerCase().includes(q)));
 const start=page*size;
 function draw(tag,block){let section=document.querySelector(block);section.replaceChildren();
 return cells=>{const tr=section.insertRow();for(const cell of cells){const td=document.createElement(tag);td.textContent=cell;tr.append(td)}}}
 draw("th","thead")(header);show.slice(start,start+size).forEach(draw("td","tbody"));
 el("total").textContent=show.length?(start+1)+"–"+Math.min(show.length,start+size)+" из "+show.length:"Нет записей";
 el("prev").disabled=!page;el("next").disabled=start+size>=show.length;
 document.querySelector("article").scrollTop=0;
}
for(const id of ["group","query","used","acts"]) el(id).oninput=()=>{page=0;el("acts").disabled=el("group").value==="3";if(el("acts").disabled)el("acts").checked=false;render()};
el("next").onclick=()=>{page++;render()};el("prev").onclick=()=>{page--;render()};render();
</script></html>"""
    counts = (
        f"{stats['native']} нативных функций из файлов игры, {stats['talv_only']} дополнительных имён Talv. "
        f"{stats['all_actions']} действий редактора в {stats['xml_files']} файлах. "
        f"{stats['native_runtime']} имён из файлов игры вызываются непосредственно модом."
    )
    data = json.dumps(groups, ensure_ascii=False).replace("<", r"\u003c")
    (folder / "index.html").write_text(
        doc.replace("COUNTS", html.escape(counts)).replace("DATASET", data),
        encoding="utf-8",
    )


def audit(args):
    folder, root = args.output, args.casc
    folder.mkdir(exist_ok=True, parents=True)
    paths = sorted(root.rglob("*.galaxy"))
    xml = sorted(root.rglob("*.triggerlib")) + sorted(root.rglob("*.sc2lib"))
    if not any(p.name.lower() == "natives.galaxy" for p in paths) or not xml:
        raise ValueError("Expected installed TriggerLibs in the CASC export")
    sources, sigs = entries(paths, root)
    extra, talv = entries([args.talv] if args.talv else [], None)
    all_sigs = {
        name: sigs.get(name, talv.get(name)) for name in sigs.keys() | talv.keys()
    }
    if any(len(s) != 1 for s in sigs.values()):
        raise ValueError("Conflicting installed signatures")
    tested = probes(all_sigs)
    libraries, origins = [], defaultdict(list)
    for path in paths:
        for fn in functions(read(path)):
            # Reconstruct paths from native seeds independently of the bundled library index.
            fn.waits = [
                (n, line)
                for n, line in fn.waits
                if n in NATIVE_WAITS
                or n == "TriggerExecute"
                or (n.startswith("WaitFor") and n not in LIBRARY_WAITS)
            ]
            libraries.append(fn)
            origins[fn.name].append(f"{path.relative_to(root).as_posix()}:{fn.line}")
    wait_paths = path_to_wait(libraries, suspending(libraries))
    arities = defaultdict(set)
    for fn in libraries:
        arities[fn.name].add(len([x for x in fn.arguments.split(",") if x.strip()]))
    gui, titles, forms = gui_rows(xml, root, all_sigs, origins, arities)
    actions = defaultdict(set)
    for row, _ in gui.values():
        key, uid, _, flags, symbol = row
        if symbol and "Action" in flags.split(","):
            actions[symbol].add(key + "/" + uid)
    module = list(functions(read(args.module)))
    runtime = indexed(module)
    defs = {
        f.name: (
            f.kind,
            tuple(arg.split()[0] for arg in f.arguments.split(",") if arg.strip()),
        )
        for f in module
    }
    source = list(functions(read(args.map))) if args.map else []
    game = indexed(f for f in source if not f.name.startswith(OWN))
    result = list(functions(read(args.expanded))) if args.expanded else []
    replay = indexed(f for f in result if RESTORE.fullmatch(f.name))
    wrapped = indexed(
        f
        for f in result
        if f.name not in defs and not f.name.startswith(("libA55E0401_", "ums_"))
    )
    wrappers = {n: "UMSX_" + n for n in OBSERVERS}
    wrappers.update(
        TimerStart="UMSX_Start",
        TimerRestart="UMSX_Restart",
        DialogControlFadeTransparency="UMSX_Fade",
    )
    failed = sorted(
        n
        for n, w in wrappers.items()
        if (
            w not in defs
            or (
                n in all_sigs
                and (defs[w] not in all_sigs[n] or w + "(" not in tested[n][0])
            )
        )
    )
    rows = []
    for name in sorted(all_sigs):
        source_kind = "SC2" if name in sigs else "Talv"
        call, pause = tested[name]
        signature = " | ".join(
            f"{r} {name}({', '.join(a)})" for r, a in sorted(all_sigs[name])
        )
        rows.append(
            [
                name,
                source_kind,
                signature,
                ", ".join(sorted(actions.get(name, ()))),
                len(runtime.get(name, ())),
                len(game.get(name, ())),
                len(replay.get(name, ())),
                len(wrapped.get(wrappers.get(name, ""), ())),
                int(pause),
                call,
                ", ".join(runtime.get(name, ())),
                ", ".join(game.get(name, ())),
                ", ".join(replay.get(name, ())),
                ", ".join(sources.get(name, ()) or extra.get(name, ())),
            ]
        )
    save_table(
        folder,
        "Galaxy.csv",
        [
            "Функция",
            "Источник",
            "Сигнатура",
            "ID действий",
            "Вызовы в моде",
            "Вызовы карты",
            "В выбранных функциях загрузки",
            "Вызовы адаптера",
            "Может ждать",
            "Преобразование пробы",
            "Мод",
            "Карта",
            "Загрузка",
            "Объявления",
        ],
        rows,
    )
    refs, local = map_ids(args.map)
    save_table(
        folder,
        "Local.csv",
        ["Библиотека", "ID", "Действие", "Ссылки XML карты"],
        (
            [lib, uid, int(flag), refs[lib, uid]]
            for (lib, uid), flag in sorted(local.items())
        ),
    )

    gui_table = []
    for row, paths_xml in sorted(gui.values()):
        key, uid, label, flags, symbol = row
        gui_table.append(
            [
                key,
                uid,
                label,
                flags,
                symbol,
                len(runtime.get(symbol, ())),
                len(game.get(symbol, ())),
                " → ".join(wait_paths.get(symbol, ())),
                ", ".join(paths_xml),
                titles.get(f"{key}_{uid}", ""),
                refs[key, uid],
            ]
        )
    save_table(
        folder,
        "GUI.csv",
        [
            "Библиотека",
            "ID",
            "Имя",
            "Флаги",
            "Сопоставление",
            "Мод",
            "Карта",
            "Возможное ожидание",
            "XML",
            "Заголовок",
            "Ссылки XML карты",
        ],
        gui_table,
    )
    save_table(
        folder,
        "Libraries.csv",
        ["Функция", "Действия", "Мод", "Карта", "Возможное ожидание", "Определения"],
        (
            [
                n,
                ", ".join(sorted(actions.get(n, ()))),
                len(runtime.get(n, ())),
                len(game.get(n, ())),
                " → ".join(wait_paths.get(n, ())),
                ", ".join(origins[n]),
            ]
            for n in sorted(origins)
        ),
    )
    ids = [row for row in gui_table if "Action" in row[3].split(",")]

    # Give every editor action an evidence label, including inline and unresolved nodes.
    def evidence(row):
        n = row[4]
        if not n:
            return forms.get((row[0], row[1]), "unresolved")
        if n in ("Wait", "WaitForCutsceneToEnd"):
            return "Есть продолжение для поддерживаемых форм"
        if n in NATIVE_WAITS or n == "TriggerExecute" or n in wait_paths:
            return "Проверить ожидание и контекст вызова"
        if n in wrappers and n in tested and n not in failed:
            return "Адаптер прошёл проверку сигнатуры и пробы"
        if n in replay:
            return "Прямой вызов в выборке загрузки"
        if n in tested and tested[n][0]:
            return "Изолированная проба преобразована"
        if n in runtime:
            return "Только свидетельство вызова в моде"
        return "Прямых свидетельств в выборке нет"

    save_table(
        folder,
        "Actions.csv",
        [
            "Библиотека",
            "ID",
            "Заголовок",
            "Символ",
            "Что установлено",
            "Ссылки XML карты",
            "Мод",
            "Карта",
            "Возможное ожидание",
        ],
        (
            [r[0], r[1], r[9] or r[2], r[4], evidence(r), r[10], r[5], r[6], r[7]]
            for r in ids
        ),
    )
    save_table(
        folder,
        "Resolved.csv",
        ["Library", "ID", "Title", "Form", "Symbol", "Wait path", "Map references"],
        (
            [r[0], r[1], r[9] or r[2], forms[r[0], r[1]], r[4], r[7], r[10]]
            for r in ids
            if (r[0], r[1]) in forms
        ),
    )
    actual = sigs.keys()
    base = {
        n
        for n in actual
        if any("core.sc2mod/" in p and "tactical/" not in p for p in sources[n])
    }
    stats = {
        "galaxy_files": len(paths),
        "xml_files": len(xml),
        "base": len(base),
        "native": len(actual),
        "talv_only": len(talv.keys() - actual),
        "probed": len(tested),
        "native_actions": len(actual & actions.keys()),
        "native_runtime": len(actual & runtime.keys()),
        "native_actions_runtime": len(actual & runtime.keys() & actions.keys()),
        "native_map": len(actual & game.keys()),
        "native_actions_map": len(actual & game.keys() & actions.keys()),
        "native_wait_names": sorted(n for n in actual if "wait" in n.lower()),
        "missed_wait_names": sorted(
            n for n in actual if "wait" in n.lower() and n not in NATIVE_WAITS
        ),
        "all_actions": len(ids),
        "action_evidence": dict(Counter(evidence(r) for r in ids)),
        "core_actions": sum(r[0] == "Ntve" for r in ids),
        "editor_forms": dict(Counter(forms.values())),
        "action_mapping": dict(
            Counter(
                "SC2"
                if r[4] in actual
                else "Galaxy"
                if r[4] in origins
                else "Talv"
                if r[4] in talv
                else forms.get((r[0], r[1]), "unresolved")
                for r in ids
            )
        ),
        "local_action_ids": sum(local.values()),
        "local_action_map_ids": sum(
            bool(refs[key]) for key, flag in local.items() if flag
        ),
        "gui_action_map_ids": sum(bool(r[10]) for r in ids),
        "gui_map_missing_ids": sorted(
            f"{lib}/{uid}"
            for lib, uid in refs
            if (lib, uid) not in gui and (lib, uid) not in local
        ),
        "gui_map_action_refs": sum(r[10] for r in ids),
        "gui_count": len(gui_table),
        "library_names": len(origins),
        "potential_library_wait": len(wait_paths),
        "missing_library_effects": sorted(wait_paths.keys() - LIBRARY_WAITS),
        "missing_library_actions": sorted(
            (actions.keys() & wait_paths.keys()) - LIBRARY_WAITS
        ),
        "action_library_wait": sorted(actions.keys() & wait_paths.keys()),
        "map_library_wait": {
            n: len(game[n]) for n in sorted(game.keys() & wait_paths.keys())
        },
        "observer_count": len(wrappers.keys() & all_sigs.keys()),
        "observer_error": failed,
        "map_observer_sites": {
            n: [len(game[n]), len(wrapped.get(w, ()))]
            for n, w in sorted(wrappers.items())
            if n in game
        },
        "input_sha256": {
            p.name if key is None else key: hashlib.sha256(p.read_bytes()).hexdigest()
            for key, p in [
                (None, args.module),
                ("original", args.map),
                ("expanded", args.expanded),
                (None, args.talv),
            ]
            if p
        },
    }
    (folder / "audit.json").write_text(
        json.dumps(stats, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    print(
        {k: v if not isinstance(v, (list, dict)) else len(v) for k, v in stats.items()}
    )
    print(stats["action_mapping"], stats["observer_error"], stats["map_library_wait"])
    names = {
        n: (len(runtime.get(n, ())), len(game.get(n, ())), wait_paths.get(n, ()))
        for n in origins
    }
    sites = [
        [
            n,
            ", ".join(s.rsplit("@", 1)[1] for s in game[n]),
            len(runtime.get(n, ())),
            ", ".join(sorted(set(s.split("@")[0] for s in replay.get(n, ())))),
            len(wrapped.get(wrappers.get(n, ""), ())),
        ]
        for n in sorted(game.keys() & (all_sigs.keys() | origins.keys()))
    ]
    export_html(folder, stats, rows, gui_table, names, actions, sites)
    if failed or stats["missed_wait_names"] or stats["missing_library_effects"]:
        raise ValueError("Check adapter bindings and native suspension declarations")
    return stats, rows, gui_table


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("casc", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--talv", type=Path)
    cli.add_argument("--module", type=Path, default=MODULE)
    cli.add_argument("--map", type=Path)
    cli.add_argument("--expanded", type=Path)
    options = cli.parse_args()
    audit(options)
