"""Resolve declared SC2Mod dependencies without copying or editing library code."""
import os
from pathlib import Path
import re
import xml.etree.ElementTree as ET

from .globals import declarations
from ..source import clean


def read_source(mod, filename):
    return read_member(mod, "Base.SC2Data\\" + filename)


def read_member(mod, filename):
    if mod.is_dir():
        path = mod / filename.replace("\\", "/")
        if not path.resolve().is_relative_to(mod.resolve()) or not path.is_file():
            return ""
        if path.stat().st_size > 16_777_216:
            raise ValueError("Oversized library script")
        return path.read_text("utf-8-sig")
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
        root = ET.fromstring(triggers)
        labels = {}
        for locale in ("enUS", "ruRU"):
            strings = read_member(mod, locale + r".SC2Data\LocalizedData\TriggerStrings.txt")
            if strings:
                for uid, name in re.findall(
                    r"(?m)^Variable/Name/lib_"+re.escape(library)+r"_(\w+)=([^\r\n]+)", strings
                ):
                    labels[uid] = name
                break
    except (ValueError, ET.ParseError, OSError):
        return {}
    containers = [n for n in root.findall("Library") if n.get("Id")==library]
    if len(containers) != 1:
        return {}
    result = {}
    variables = {n.get("Id"):n for n in containers[0].findall("Element[@Type='Variable']")}
    records = {n.get("Id"):n for n in containers[0].findall("Element[@Type='Structure']")
               if n.find("Disabled") is None}
    def label(n):
        return (n.findtext("Identifier") or labels.get(n.get("Id"),"")).replace(" ","")
    # Local variables and record members share the GUI variable table with
    # globals. Bind by declaration owner before checking global name collisions.
    scoped = {
        ref.get("Id")
        for parent in containers[0].findall("Element")
        if parent.get("Type") in {"FunctionDef", "Trigger", "Structure"}
        for ref in parent.findall("Variable[@Type='Variable']")
        if ref.get("Library", library) == library
    }
    for node in variables.values():
        if node.get("Id") in scoped:
            continue
        info = node.find("VariableType")
        if info is None or info.find("Type") is None:
            continue
        name = label(node)
        if not re.fullmatch(r"[a-zA-Z_]\w*",name):
            continue
        key = name.casefold()
        if key in result or info.find("Constant") is not None:
            result[key] = None
        else:
            result[key] = info.find("Type").get("Value")
            link = info.find("TypeElement[@Type='Structure']")
            if (structures is not None and link is not None and link.get("Library",library)==library
                    and link.get("Id") in records):
                fields = []
                for item in records[link.get("Id")].findall("Variable[@Type='Variable']"):
                    member = variables.get(item.get("Id"))
                    if (member is None or item.get("Library",library)!=library or
                            member.find("VariableType/Type") is None):
                        fields = []
                        break
                    if member.find("Disabled") is None:
                        fields.append((label(member),member.find("VariableType/Type").get("Value")))
                if fields:
                    structures[key] = fields
    return result


def verified_record(record, gui):
    """Match GUI members to ordered Recovery AST declarations. Integers may be UI handles."""
    if not record or not gui or len(record)!=len(gui):
        return False
    labels=[label.replace("(","").replace(")","").casefold() for label,_ in gui]
    if len(set(labels))!=len(labels):
        return False
    for (name,kind,dims,_),(label,semantic) in zip(record,gui):
        if (not name.startswith("lv_") or name[3:].casefold()!=label.replace("(","").replace(")","").casefold()
                or semantic not in {"int","preset","bool","text","string","fixed","point","playergroup"}
                or kind != ("int" if semantic=="preset" else semantic)):
            return False
    return True


def mixed_layout_members(root, record, gui, recipes):
    """Project only GUI-confirmed, non-input hooks from an otherwise opaque record."""
    if not record or not gui or len(record) != len(gui):
        return {}
    labels = [label.replace("(", "").replace(")", "").casefold() for label, _ in gui]
    if len(set(labels)) != len(labels):
        return {}
    projection = {}
    for (member, kind, dims, _), label, (_, semantic) in zip(record, labels, gui):
        if not member.startswith("lv_") or member[3:].casefold() != label:
            return {}
        path = root + "." + member
        if kind != "int" or dims or semantic != "control" or path not in recipes:
            continue
        hooks = recipes[path]
        if len(hooks) != 1:
            continue
        indices, control, _ = hooks[0]
        if not indices and control in {"c_triggerControlTypePanel", "c_triggerControlTypeLabel",
                                       "c_triggerControlTypeButton", "c_triggerControlTypeImage"}:
            projection[path] = hooks
    return projection


def reference_targets(code, names, folder):
    if not names:
        return {}
    import json
    from ..frontend.recovery_ast import _worker_parser, _parser_input, index
    from ..compiler.regions import placed_regions
    vm,_ = _worker_parser()
    table = json.loads(vm.get("umsStaticReferences")(_parser_input(code),json.dumps(sorted(names))) or "{}")
    regions=set(placed_regions(folder))
    triggers={n for n,t,d,_ in index(code).get("state",{}).get("globals",()) if t=="trigger" and not d}
    result={}
    for name,ids in table.items():
        valid=regions if names[name]=="region" else triggers
        if ids and set(ids)<=valid:
            result[name]=tuple(sorted(set(ids)))
    return result


def external_state(folder, code, dependencies, warnings, timed=None, private=None, refs=None, layouts=None, vision=None, widgets=None, projected=None, clocks=None, startup=None, session_modes=None, waits=None, loops=None, library_graph=None, transparent=None, passive=None, clock_ages=None):
    doc = folder / "DocumentInfo"
    if not doc.is_file():
        return []
    roots = [Path(p) for p in dependencies]
    roots += [Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "StarCraft II"]
    mods = []
    for item in ET.parse(doc).findall(".//Dependencies/Value"):
        relative = (item.text or "").replace("\\", "/").split("file:")[-1]
        if not re.fullmatch(r"Mods/[^:]+\.SC2Mod", relative, re.I) or ".." in relative.split("/"):
            continue
        for base in roots:
            path = base / relative
            if path.exists() and path.resolve().is_relative_to(base.resolve()):
                mods.append(path)
                break
    names = set(re.findall(r"\blib\w+_g[vt]_\w+", clean(code)))
    from .identities import declared_banks
    profile_banks = declared_banks(folder)
    result = []
    known = set()
    callbacks = {}
    providers = {}
    stamps = {}
    for lib in sorted(set(re.findall(r'(?m)^\s*include\s+"(Lib\w+?)(?:_h)?(?:\.galaxy)?"', code))):
        prefix = "lib" + lib[3:] + "_gv_"
        handler_prefix = "lib" + lib[3:] + "_gt_"
        if not any(n.startswith((prefix, handler_prefix)) for n in names):
            continue
        for mod in reversed(mods):
            try:
                body = read_source(mod, lib + ".galaxy")
                header = read_source(mod, lib + "_h.galaxy")
                if not body and not header:
                    continue
                providers[lib]=(header,body)
                entries = list(declarations(header + "\n" + body))
                structures = {}
                typed = variable_types(mod, lib[3:], structures)
                from ..frontend.recovery_ast import index
                ast = index(header + "\n" + body)
                if library_graph is not None and not ast["errors"]:
                    from .cursor_dependencies import add_library
                    add_library(library_graph, lib, ast)
                    if hasattr(library_graph, "providers"):
                        library_graph.providers[lib] = header + "\n" + body
                state = {} if ast["errors"] else ast.get("state",{})
                records = dict(state.get("records",()))
                source_types = {name:kind for name,kind,_,_ in state.get("globals",())}
                record_decls = {decl[1]:decl for decl in entries if decl[0]=="struct"}
                from ..frontend.recovery_ast import imported_clocks
                clock_sites = imported_clocks(header+"\n"+body, code, {
                    n for n in names if n.startswith(prefix) and source_types.get(n)=="timer"
                })
                if clock_ages is not None and clock_sites:
                    from ..frontend.recovery_ast import clock_age_arrays
                    for field, clock, reads, writes in clock_age_arrays(header+"\n"+body, code, clock_sites):
                        if field.startswith(prefix) and field not in names:
                            stamps[field] = (lib, clock, reads, writes)
                imported = {}
                requested = [n for n in names if n.startswith(handler_prefix) and source_types.get(n)=="trigger"]
                if requested:
                    import json
                    from ..frontend.recovery_ast import _worker_parser, _parser_input
                    vm,_ = _worker_parser()
                    imported = json.loads(vm.get("umsImportedTriggers")(
                        _parser_input(header+"\n"+body+"\n"+code), json.dumps(sorted(requested))))
                bound_records = set()
                layout_rows={}
                durable={}
                retired_ui={}
                if widgets is not None and ast.get("widgets") and "DialogCreate" in body:
                    from .external_widgets import persistent_widgets, retirement_reasons
                    retired_ui = retirement_reasons(ast, header, body, lib)
                    durable = persistent_widgets(ast, index(code))
                if layouts is not None and "DialogControlHookupStandard" in body:
                    combined=index(header+"\n"+body+"\n"+code)
                    # Only executable calls can clear a panel. Prototypes,
                    # comments and localized text can contain the same name.
                    if not combined["errors"] and not any(
                        fn == "DialogControlDestroyAll" for _, _, _, fn, _ in combined["calls"]
                    ):
                        layout_rows=dict(combined["stockRecipes"])
                candidates = {name:kind for kind,name,dims,_ in entries
                              if name in names and not dims and kind in ("trigger","region")}
                targets = reference_targets(header+"\n"+body+"\n"+code,candidates,folder) if refs is not None else {}
                if timed is not None and "libNtve_gf_KillModel" in body:
                    from ..frontend.recovery_ast import _worker_parser, _parser_input
                    import json
                    vm,_=_worker_parser()
                    found=vm.get("umsLifetimeHelpers")(_parser_input(body))
                    timed.update(n for n in json.loads(found or "[]") if n.startswith("lib"+lib[3:]+"_"))
            except Exception as exc:
                warnings.append(f"ExternalSkipped\tlibrary\t{lib}\t{type(exc).__name__}")
                continue
            for decl in entries:
                kind, name, _, _ = decl
                if kind=="const" and name.startswith("lib"+lib[3:]+"_") and name not in known:
                    known.add(name)
                    result.append(decl)
                    continue
                if name in requested and name not in known and kind=="trigger" and not decl[2]:
                    known.add(name)
                    if name in imported:
                        result.append(decl)
                        callbacks[name] = imported[name]
                        warnings.append(f"ExternalBinding\ttrigger\t{name}\tLive library callback {imported[name]}, enabled state and logical counters. Lifetime reported separately")
                    else:
                        warnings.append(f"ExternalSkipped\ttrigger\t{name}\tAmbiguous callback lifetime or alias")
                    continue
                if not name.startswith(prefix) or name in known:
                    continue
                gui = typed.get(name[len(prefix):].casefold())
                if private is not None and kind=="string" and name in names and not decl[2]:
                    from .field_names import library_credential
                    if library_credential(name,kind):
                        from ..frontend.recovery_ast import _worker_parser, _parser_input
                        vm,_=_worker_parser()
                        writes=vm.get("umsConfigWrites")
                        if (writes(_parser_input(header+"\n"+body),name)=="[1,0]" and
                                writes(_parser_input(code),name)=="[0,1]"):
                            private.add(name)
                if (vision is not None and kind=="revealer" and name in names and len(decl[2])==1
                        and source_types.get(name)==kind and gui=="revealer"):
                    from ..compiler.regions import placed_regions
                    from ..frontend.recovery_ast import _worker_parser, _parser_input
                    vm,_=_worker_parser()
                    region=vm.get("umsPlayerVision")(_parser_input(header+"\n"+body+"\n"+code),name)
                    if region and region in placed_regions(folder):
                        vision[name]=region
                        result.append(decl)
                        warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} player array and placed region")
                        continue
                if kind == "const":
                    result.append(decl)
                elif kind in ("unit", "unitgroup") or (name in names and kind in ("bool", "fixed", "point", "string")):
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name}")
                elif name in names and (
                    kind in ("playergroup", "datetime") or
                    (kind == "int" and gui == "int")
                ):
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} verified value")
                elif (name in names and source_types.get(name)==kind and kind=="int"
                      and gui in ("dialog","control") and durable.get(name+"[]"*len(decl[2]))==gui.title()):
                    result.append(decl)
                    widgets[name+"[]"*len(decl[2])]=gui.title()
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\tVerified external {gui} constructor")
                elif (name in names and source_types.get(name)==kind and gui=="struct" and not decl[2]
                      and kind in record_decls and records.get(kind)
                      and structures.get(name[len(prefix):].casefold())
                      and len(records[kind])==len(structures[name[len(prefix):].casefold()])
                      and all(field_kind=="int" and not dims and member=="lv_"+label
                              and semantic in ("dialog","control") and durable.get(name+"."+member)==semantic.title()
                              for (member,field_kind,dims,_),(label,semantic) in zip(
                                  records[kind], structures[name[len(prefix):].casefold()]))):
                    if kind not in bound_records:
                        result.append(record_decls[kind])
                        bound_records.add(kind)
                    result.append(decl)
                    for member,*_ in records[kind]:
                        path=name+"."+member
                        widgets[path]=durable[path]
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\tVerified external UI record")
                elif (kind=="bank" and name in names and profile_banks and gui=="bank"
                      and source_types.get(name)==kind):
                    result.append(decl)
                    warnings.append(f"ExternalBank\t{kind}\t{name}\tVerified reference via BankList.xml. External profile contents remain live")
                elif (name in names and source_types.get(name)==kind and gui=="struct" and not decl[2]
                      and kind in record_decls and records.get(kind)
                      and all(field_kind=="int" and not dims and name+"."+member in layout_rows
                              for member,field_kind,dims,_ in records[kind])):
                    if kind not in bound_records:
                        result.append(record_decls[kind])
                        bound_records.add(kind)
                    result.append(decl)
                    for member,*_ in records[kind]:
                        path=name+"."+member
                        layouts[path]=layout_rows[path]
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} direct layout hooks")
                elif name in targets and source_types.get(name)==kind:
                    refs[name]=targets[name]
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} validated references")
                elif (name in names and source_types.get(name)==kind and
                      (kind in ("timer","text") or (kind=="int" and gui=="preset"))):
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} AST {gui or kind}")
                    if kind=="timer" and name in clock_sites:
                        if clocks is not None and not clock_sites[name]:
                            clocks.add(name)
                        offset=header.count("\n")+1
                        for fn,line in clock_sites[name]:
                            location = (f"{lib}_h.galaxy:{line}" if line<=offset
                                        else f"{lib}.galaxy:{line-offset}")
                            warnings.append(f"ExternalClockAccess\t{fn}\t{name}\t{location} native access outside UMS")
                elif (name in names and source_types.get(name)==kind and gui=="struct"
                      and kind in record_decls and verified_record(records.get(kind),
                          structures.get(name[len(prefix):].casefold()))):
                    if kind not in bound_records:
                        result.append(record_decls[kind])
                        bound_records.add(kind)
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name} verified record")
                elif name in names:
                    if (projected is not None and layout_rows and gui=="struct" and not decl[2]
                            and source_types.get(name)==kind and name not in combined.get("wholeRecords", ())):
                        members = mixed_layout_members(name, records.get(kind),
                            structures.get(name[len(prefix):].casefold()), layout_rows)
                        for path, hooks in members.items():
                            layouts[path] = hooks
                            projected.append((path, "Control", []))
                            warnings.append(f"ExternalBinding\tcontrol\t{path}\t{mod.name} verified mixed layout member")
                        if members:
                            for field, field_type, *_ in records[kind]:
                                if name+"."+field not in members:
                                    warnings.append(f"ExternalUnboundMember\t{field_type}\t{name}.{field}\tLive library owns this field")
                    reason = retired_ui.get(name+"[]"*len(decl[2]), "Unverified library state")
                    warnings.append(f"ExternalSkipped\t{kind}\t{name}\t{reason}")
                known.add(name)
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
        from .layout_defaults import documents, transparent_routes
        try:
            docs = documents([*mods, folder], read_member)
            transparent.update(transparent_routes(layouts, docs))
            if passive is not None and docs and providers:
                from .layout_defaults import passive_routes
                sources=[code,*(text for pair in providers.values() for text in pair)]
                # Unresolved project includes could mutate or alias a stock hook.
                imports={name.removesuffix("_h") for text in sources for name in
                         re.findall(r'(?m)^\s*include\s+"([^"]+?)(?:\.galaxy)?"',text)}
                if imports <= set(providers) | {"TriggerLibs/NativeLib","TriggerLibs/natives"}:
                    passive.update(passive_routes(layouts,docs,sources))
        except (ValueError, OSError, ET.ParseError) as exc:
            warnings.append(f"ExternalLayoutDeferred\tControl\tXML defaults\t{exc}")
    if startup is not None and callbacks:
        from .library_triggers import prove_bindings
        try:
            startup.update(prove_bindings(code, roots, mods, callbacks, refs or {}, warnings, session_modes, waits, loops))
        except (OSError, ValueError, ET.ParseError) as exc:
            warnings.append(f"LibraryStartupDeferred\ttrigger\tclosure\t{exc}")
    return result
