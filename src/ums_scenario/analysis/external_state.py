"""Resolve declared SC2Mod dependencies without copying or editing library code."""
import os
from pathlib import Path

from .globals import declarations
from ..native import core
from ..frontend.recovery_ast import _analysis, index


def read_source(mod, filename):
    return read_member(mod, "Base.SC2Data\\" + filename)


def read_member(mod, filename):
    if mod.is_dir():
        return core.library_component(mod, filename)
    import mpyq
    with mod.open("rb") as stream:
        archive = mpyq.MPQArchive(stream, listfile=False)
        key = filename
        entry = archive.get_hash_table_entry(key)
        if not entry:
            return ""
        if archive.block_table[entry.block_table_index].size > 16_777_216:
            raise ValueError("Oversized library script")
        return (archive.read_file(key) or b"").decode("utf-8-sig")


def variable_types(mod, library, structures=None):
    """Match a unique GUI variable ID, declared type and a global in the same mod."""
    try:
        triggers = read_member(mod, "Triggers")
        if not triggers:
            return {}
        strings = ""
        for locale in ("enUS", "ruRU"):
            strings = read_member(mod, locale + r".SC2Data\LocalizedData\TriggerStrings.txt")
            if strings:
                break
        types, records = core.library_types(triggers, strings, library)
    except (ValueError, OSError):
        return {}
    if structures is not None:
        structures.update(records)
    return types


def _rows(record):
    return [(name, kind, len(dims)) for name, kind, dims, _ in record or ()]


def _hooks(recipes):
    return {path: [(bool(indices), kind) for indices, kind, _ in hooks]
            for path, hooks in recipes.items()}


def verified_record(record, gui):
    return core.library_values(_rows(record), list(map(tuple, gui or ())))


def mixed_layout_members(root, record, gui, recipes):
    keys = core.library_mixed(root, _rows(record), list(map(tuple, gui or ())), _hooks(recipes))
    return {path: recipes[path] for path in keys}


def reference_targets(code, names, folder):
    if not names:
        return {}
    return core.library_references(_analysis(), code, names, folder)


def external_state(folder, code, dependencies, warnings, timed=None, private=None, refs=None, layouts=None, vision=None, widgets=None, projected=None, clocks=None, startup=None, session_modes=None, waits=None, loops=None, library_graph=None, transparent=None, passive=None, clock_ages=None):
    doc = folder / "DocumentInfo"
    if not doc.is_file():
        return []
    roots = [Path(p) for p in dependencies]
    roots += [Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "StarCraft II"]
    mods = [Path(p) for p in core.library_paths(doc.read_text("utf-8-sig"), roots)]
    libraries, names = core.external_libraries(code)
    from .identities import declared_banks
    profile_banks = declared_banks(folder)
    result = []
    known = set()
    callbacks = {}
    providers = {}
    stamps = {}
    analysis = _analysis()
    features = (refs is not None, vision is not None, private is not None, timed is not None)
    for lib in libraries:
        prefix = "lib" + lib[3:] + "_gv_"
        for mod in reversed(mods):
            try:
                body = read_source(mod, lib + ".galaxy")
                header = read_source(mod, lib + "_h.galaxy")
                if not body and not header:
                    continue
                script = header + "\n" + body
                ages = {}
                entries = list(declarations(script))
                structures = {}
                typed = variable_types(mod, lib[3:], structures)
                ast = index(script)
                state = {} if ast["errors"] else ast.get("state",{})
                records = dict(state.get("records",()))
                source_types = {name:kind for name,kind,_,_ in state.get("globals",())}
                from ..frontend.recovery_ast import imported_clocks
                clock_sites = imported_clocks(script, code, {
                    n for n in names if n.startswith(prefix) and source_types.get(n)=="timer"
                })
                if clock_ages is not None and clock_sites:
                    from ..frontend.recovery_ast import clock_age_arrays
                    for field, clock, reads, writes in clock_age_arrays(script, code, clock_sites):
                        if field.startswith(prefix) and field not in names:
                            ages[field] = (lib, clock, reads, writes)
                layout_rows={}
                durable={}
                retired_ui={}
                if widgets is not None and ast.get("widgets") and "DialogCreate" in body:
                    from .external_widgets import persistent_widgets, retirement_reasons
                    retired_ui = retirement_reasons(ast, header, body, lib)
                    durable = persistent_widgets(ast, index(code))
                if layouts is not None and "DialogControlHookupStandard" in body:
                    combined=index(script+"\n"+code)
                    # Only executable calls can clear a panel. Prototypes,
                    # comments and localized text can contain the same name.
                    if not combined["errors"] and not any(
                        fn == "DialogControlDestroyAll" for _, _, _, fn, _ in combined["calls"]
                    ):
                        layout_rows=dict(combined["stockRecipes"])
                facts = dict(
                    library=lib, provider=mod.name, names=names, known=known,
                    rows=[(name, kind, len(dims) if kind != "struct" else 0)
                          for kind, name, dims, _ in entries],
                    types=typed, members=structures, declarations=source_types,
                    records={k: _rows(v) for k, v in records.items()},
                    durable=durable, retired=retired_ui, hooks=_hooks(layout_rows),
                    profiles=bool(profile_banks),
                    blocked_records=set(combined.get("wholeRecords", ())) if layout_rows else set(),
                    project=projected is not None, header_lines=header.count("\n")+1,
                    clock_sites={k: list(map(tuple, v)) for k, v in clock_sites.items()},
                )
                plan = core.library_plan(analysis, folder, (script, body, code), features, facts)
            except Exception as exc:
                warnings.append(f"ExternalSkipped\tlibrary\t{lib}\t{type(exc).__name__}")
                continue
            # A failed provider must leave no callback edges, timers or helper
            # witnesses behind when the next installed mod is considered.
            providers[lib] = (header, body)
            stamps.update(ages)
            if timed is not None:
                timed.update(plan["helpers"])
            if library_graph is not None and not ast["errors"]:
                from .cursor_dependencies import add_library
                add_library(library_graph, lib, ast)
                if hasattr(library_graph, "providers"):
                    library_graph.providers[lib] = script
            known = plan["known"]
            callbacks.update(plan["callbacks"])
            result.extend(entries[i] for i in plan["declarations"])
            warnings.extend(plan["reports"])
            if widgets is not None:
                widgets.update(plan["widgets"])
            if private is not None:
                private.update(plan["private"])
            if clocks is not None:
                clocks.update(plan["clocks"])
            for name in plan["vision"]:
                vision[name] = plan["regions"][name]
            for name in plan["references"]:
                refs[name] = plan["targets"][name]
            for path in plan["layouts"]:
                layouts[path] = layout_rows[path]
            for path in plan["projected"]:
                layouts[path] = layout_rows[path]
                projected.append((path, "Control", []))
            break
        else:
            warnings.append(f"ExternalSkipped\tlibrary\t{lib}\tSource unavailable")
    if stamps:
        # A second provider may also consume an absolute timestamp.
        selected = {name for kind, name, *_ in result if kind == "timer"}
        for field, (lib, clock, reads, writes) in sorted(stamps.items()):
            if clock not in selected or any(field in text for other, pair in providers.items()
                                            if other != lib for text in pair):
                continue
            decls = [entry for entry in declarations("\n".join(providers[lib]))
                     if entry[1] == field and entry[0] == "fixed" and len(entry[2]) == 1]
            if len(decls) == 1:
                result.append(decls[0])
                clock_ages[field+"[i0]"] = clock
                warnings.append(f"ExternalClockAge50\tfixed\t{field}[i0]\t{clock}\t{reads}\t{writes}")
    if layouts and transparent is not None:
        from .layout_defaults import documents, isolated, routes
        try:
            docs = documents([*mods, folder], read_member)
            inherited, candidates = routes(layouts, docs)
            transparent.update(inherited)
            if passive is not None and candidates and providers:
                sources=[code,*(text for pair in providers.values() for text in pair)]
                # Unresolved project includes could mutate or alias a stock hook.
                if core.library_passive(sources, set(providers)):
                    passive.update(isolated(candidates, sources))
        except (ValueError, OSError) as exc:
            warnings.append(f"ExternalLayoutDeferred\tControl\tXML defaults\t{exc}")
    if startup is not None and callbacks:
        from .library_triggers import prove_bindings
        try:
            startup.update(prove_bindings(code, roots, mods, callbacks, refs or {}, warnings, session_modes, waits, loops))
        except (OSError, ValueError) as exc:
            warnings.append(f"LibraryStartupDeferred\ttrigger\tclosure\t{exc}")
    return result
