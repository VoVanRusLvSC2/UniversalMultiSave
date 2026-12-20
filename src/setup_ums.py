"""Install UMS into a fresh editable copy. No changes to the SC2 installation."""
import argparse
import json
import os
import re
import shutil
import sys
import tempfile
import zipfile
from ums_scenario.undo import restore_components, undo_path, write_undo
import xml.etree.ElementTree as ET
from pathlib import Path, PureWindowsPath

import scenario_bind as bind
from ums_scenario.installation import LIB, add_start, default_id

MOD = Path(__file__).resolve().with_name("UniversalMultiSave.SC2Mod")


def stage_map(source, folder):
    """Read an editable archive or components directory into a private work folder."""
    if source.is_dir():
        if any(p.is_symlink() or getattr(p,"is_junction",lambda: False)() for p in source.rglob("*")):
            raise ValueError("Choose a map without symbolic links or junctions.")
        shutil.copytree(source, folder)
        return
    if source.suffix.lower() != ".sc2map":
        raise ValueError("Choose an editable .SC2Map or ComponentList.SC2Components.")
    try:
        import mpyq
    except ImportError as exc:
        raise ValueError("Use the bundled app or export SC2Components in the editor.") from exc
    with source.open("rb") as stream:
        archive = mpyq.MPQArchive(stream)
        if not archive.files or len(archive.files) > 50000:
            raise ValueError("Export SC2Components in the editor to keep every file.")
        known = set()
        for raw in archive.files:
            name = raw.decode("utf-8")
            path = PureWindowsPath(name)
            if (not path.parts or path.anchor or ":" in name or ".." in path.parts or
                    any(p.endswith((" ", ".")) or PureWindowsPath(p).is_reserved() for p in path.parts)
                    or path in known):
                raise ValueError("Unsafe or duplicate archive path.")
            known.add(path)
            destination = folder.joinpath(*path.parts)
            if not destination.resolve().is_relative_to(folder.resolve()):
                raise ValueError("Archive entry outside the map.")
            entry = archive.get_hash_table_entry(raw)
            if entry is None:
                raise ValueError("Incomplete file list. Export SC2Components first.")
            size = archive.block_table[entry.block_table_index].size
            data = archive.read_file(raw) or b""
            if len(data) != size:
                raise ValueError("Incomplete archive entry. Export SC2Components first.")
            destination.parent.mkdir(exist_ok=True, parents=True)
            destination.write_bytes(data)
        # Reject unlisted files instead of publishing a silently truncated map.
        listed = {archive.get_hash_table_entry(f).block_table_index for f in archive.files}
        for special in (b"(listfile)", b"(attributes)", b"(signature)"):
            entry = archive.get_hash_table_entry(special)
            if entry: listed.add(entry.block_table_index)
        if any(i not in listed and b.size for i,b in enumerate(archive.block_table)):
            raise ValueError("Some files are not listed. Export SC2Components first.")


def embed(folder):
    """Install the exact editor-generated library and its local art and data."""
    xml=folder/"Triggers"
    text=bind.read(xml)
    library=ET.parse(MOD/"Triggers").find(f"Library[@Id='{LIB}']")
    if library is None: raise ValueError("Incomplete UMS distribution.")
    start=text.index(">",text.index("<TriggerData"))+1
    text=text[:start]+"\n    "+ET.tostring(library,encoding="unicode")+text[start:]
    xml.write_text(text,"utf-8")
    script=folder/"MapScript.galaxy"
    code=bind.read(script)
    body=bind.read(MOD/"Base.SC2Data/LibA55E0401.galaxy")
    # NativeLib declares libNtve_InitVariables, needed by the embedded mod itself.
    code=re.sub(r'(?mi)^[ \t]*include[ \t]+"TriggerLibs/NativeLib"[ \t]*$', '', code, count=1)
    # Map analysis has finished. The adapter must never instrument UMS itself.
    script.write_text(body+"\n"+code,"utf-8")
    for lang in {d.name for d in folder.glob("????.SC2Data") if d.name.lower()!="base.sc2data"} | {"enUS"}:
        rel=Path(lang)/"LocalizedData/TriggerStrings.txt"
        loc=folder/rel
        source=MOD/rel
        if not source.exists(): source=MOD/"enUS.SC2Data/LocalizedData/TriggerStrings.txt"
        loc.parent.mkdir(exist_ok=True,parents=True)
        existing=bind.read(loc) if loc.exists() else ""
        loc.write_text(existing+"\nTrigger/Name/AB260000=UMS - Start\n"+bind.read(source),"utf-8-sig")
    rel=Path("Base.SC2Data/UI/Layout")
    (folder/rel).mkdir(parents=True,exist_ok=True)
    if (folder/rel/"UMS.SC2Layout").exists(): raise ValueError("Existing UMS layout.")
    shutil.copyfile(MOD/rel/"UMS.SC2Layout",folder/rel/"UMS.SC2Layout")
    for file,tag in [(rel/"DescIndex.SC2Layout","Desc"),(Path("Base.SC2Data/GameData/LightData.xml"),"Catalog")]:
        target=folder/file
        target.parent.mkdir(exist_ok=True,parents=True)
        text=bind.read(target) if target.exists() else f"<{tag}></{tag}>"
        if tag=="Desc": extra='<Include path="UI/Layout/UMS.SC2Layout"/>'
        else: extra=bind.read(MOD/file).split("<Catalog>",1)[1].split("</Catalog>",1)[0]
        if f"</{tag}>" not in text:
            if re.fullmatch(rf"\s*<{tag}\s*/>\s*",text): text=f"<{tag}></{tag}>"
            else: raise ValueError(f"Cannot merge {file.name}")
        target.write_text(text.replace(f"</{tag}>","\n"+extra+f"\n</{tag}>"),"utf-8")
        ET.parse(target)
    ET.parse(xml)


def link_local_mods(folder, mods):
    """Keep installed asset mods as relative dependencies, outside the UMS library."""
    if not mods:
        return []
    xml = folder / "DocumentInfo"
    tree = ET.parse(xml, parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)))
    deps = tree.find("Dependencies")
    if deps is None:
        deps = ET.SubElement(tree.getroot(), "Dependencies")
    known = {
        spec.strip().replace("\\", "/").casefold()
        for value in deps.findall("Value")
        for spec in (value.text or "").split(",")
    }
    linked = []
    for path in mods:
        source = Path(path).resolve(strict=True)
        root = next((p for p in source.parents if p.name.casefold() == "mods"), None)
        if (root is None or source.suffix.casefold() != ".sc2mod"
                or source.name.casefold() == "universalmultisave.sc2mod"
                or any(c in source.relative_to(root).as_posix() for c in ",:\t\r\n")
                or (source.is_dir() and not (source / "DocumentInfo").is_file())
                or (source.is_file() and not source.stat().st_size)):
            raise ValueError("Выберите локальный мод из папки Mods StarCraft II. UMS уже встроена в карту.")
        ref = "file:Mods/" + source.relative_to(root).as_posix()
        if ref.casefold() not in known:
            ET.SubElement(deps, "Value").text = ref
            known.add(ref.casefold())
        if ref not in linked:
            linked.append(ref)
    ET.indent(tree, space="    ")
    tree.write(xml, encoding="utf-8", xml_declaration=True)
    return linked


def edit_manifest(source):
    """Only read scalar settings from a sibling file. Never follow paths from a map."""
    meta = source.with_suffix(".ums-edit.json")
    if not meta.is_file() or source.suffix.lower() != ".sc2map":
        return None
    data = json.loads(meta.read_text("utf-8"))
    if data.get("schema") != 1 or not isinstance(data.get("id"),str):
        raise ValueError("Invalid UMS authoring settings.")
    bind.bank_names(data["id"])
    return data


def author_folder(target):
    return target.with_name(target.stem + "_Edit.SC2Map")


def remove_ums(source, backup=None):
    """Export a new authoring copy. Keep both the game and its undo file intact."""
    source = Path(source).resolve(strict=True)
    if source.name.lower() == "componentlist.sc2components":
        source = source.parent
    if source.is_dir() and not (source / "ComponentList.SC2Components").is_file():
        raise ValueError("Выберите карту или ComponentList.SC2Components.")
    backup = Path(backup) if backup else undo_path(source)
    if not backup.is_file():
        raise ValueError("Нужен файл .ums-undo.zip именно этой сборки. Можно открыть проект Edit.")
    with tempfile.TemporaryDirectory(dir=source.parent, prefix="ums-") as work:
        result = Path(work) / "Clean.SC2Map"
        stage_map(source, result)
        try:
            restore_components(result, backup)
        except (KeyError, zipfile.BadZipFile, RuntimeError) as error:
            raise ValueError("Повреждён файл возврата UMS.") from error
        stem = source.stem + "_Clean"
        target = source.with_name(stem + ".SC2Map")
        i = 1
        while target.exists():
            i += 1
            target = source.with_name(f"{stem}_{i}.SC2Map")
        result.rename(target)
    return target


def prepare(source, map_id="", players=None, expanded=True, dependencies=(), local_mods=()):
    """Publish only a fully prepared sibling folder and matching coverage report."""
    source=Path(source).resolve(strict=True)
    if source.name.lower()=="componentlist.sc2components": source=source.parent
    if source.is_dir() and (source.parent==source or not (source/"ComponentList.SC2Components").is_file()):
        raise ValueError("Выберите ComponentList.SC2Components из папки редактируемой карты.")
    edit = edit_manifest(source)
    map_id = map_id or (edit["id"] if edit else default_id(source))
    if edit and players is None and edit.get("players"):
        players = [int(p) for p in edit["players"]]
    bind.bank_names(map_id)
    title=re.sub(r"[^a-zA-Zа-яА-ЯёЁ0-9 ._()-]"," ",source.stem).strip()[:40] or map_id
    stem = source.stem.removesuffix("_Edit") if edit else source.stem + "_UMS"
    if edit:
        title = edit.get("title",title)
        if not isinstance(title,str) or not re.fullmatch(r"[a-zA-Zа-яА-ЯёЁ0-9 ._()-]{1,40}",title):
            raise ValueError("Invalid UMS map title.")
    target=source.with_name(stem+".SC2Map")
    i=1
    while (target.exists() or target.with_suffix(".tsv").exists() or undo_path(target).exists()
           or author_folder(target).exists() or author_folder(target).with_suffix(".ums-edit.json").exists()):
        i+=1
        target=source.with_name(f"{stem}_{i}.SC2Map")
    with tempfile.TemporaryDirectory(dir=source.parent,prefix="ums-") as work:
        original=Path(work)/"Source.SC2Map"
        stage_map(source,original)
        # No GUI conversion, ID rewrites, UMS library or runtime event registrations
        # are ever written to the authoring tree. Only compile a temporary clone.
        author = source if edit else author_folder(target)
        staged_edit = Path(work)/"Edit.SC2Map"
        # Freeze the build input before inserting load_UMS. Edit may change later.
        shutil.copytree(original, staged_edit)
        link_local_mods(staged_edit, local_mods)
        add_start(original,map_id,title)
        result=Path(work)/"Result.SC2Map"
        bind.expand(original,result,expanded=expanded,keep=expanded,banks_only=not expanded,players=players,dependencies=dependencies)
        embed(result)
        linked = link_local_mods(result, local_mods)
        if linked:
            with result.with_suffix(".tsv").open("a", encoding="utf-8") as audit:
                for ref in linked:
                    audit.write(f"LocalMod\t1\t{ref}\tRequired in the game Mods folder\n")
        undo = Path(work) / "undo.zip"
        write_undo(staged_edit, result, undo)
        report=target.with_suffix(".tsv")
        if target.exists() or report.exists(): raise FileExistsError(target)
        if expanded:
            if not edit:
                settings = author.with_suffix(".ums-edit.json")
                payload = {"schema":1,"id":map_id,"title":title,"players":players}
                with settings.open("x", encoding="utf-8") as handle:
                    json.dump(payload,handle,ensure_ascii=False,indent=2)
                try:
                    staged_edit.rename(author)
                except Exception:
                    settings.unlink()
                    raise
            with result.with_suffix(".tsv").open("a",encoding="utf-8") as audit:
                audit.write(f"Authoring\t{author.name}\tEdit this source and rebuild with UMS Setup.\n")
        undo.rename(undo_path(target))
        try:
            result.with_suffix(".tsv").rename(report)
            try:
                result.rename(target)
            except Exception:
                report.unlink()
                raise
        except Exception:
            undo_path(target).unlink()
            raise
    return target


def window(smoke=False):
    """Use a worker for generation so a large map cannot freeze the window."""
    import queue
    import threading
    import tkinter as tk
    from tkinter import filedialog, ttk

    root=tk.Tk()
    root.title("Universal Multi Save   •   0.34 Beta")
    root.configure(background="#0a1622")
    root.minsize(660,500)
    root.columnconfigure(0,weight=1)
    style=ttk.Style(root)
    style.theme_use("clam")
    style.configure(".",font=("Segoe UI",11),background="#0a1622",foreground="#ebf6ff")
    style.configure("TEntry",fieldbackground="#182d42",padding=8,foreground="#ffffff",insertcolor="#ffffff")
    style.configure("TButton",background="#1d415b",padding=(12,9),borderwidth=0)
    style.configure("Go.TButton",background="#09695b",font=("Segoe UI Semibold",12))
    style.map("TButton",background=[("active","#195d77")],foreground=[("disabled","#92abb8")])
    style.map("TCheckbutton",background=[("active","#10293a")])
    panel=ttk.Frame(root,padding=(28,20))
    panel.grid(sticky="nsew")
    panel.columnconfigure(0,weight=1)
    ttk.Label(panel,text="Universal Multi Save",font=("Segoe UI Semibold",21)).grid(row=0,column=0,sticky="w")
    ttk.Label(panel,text="0.34   BETA",foreground="#68dbc4").grid(row=0,column=1,sticky="e")
    def label(row,text):
        ttk.Label(panel,text=text,foreground="#a7cadb",wraplength=600).grid(row=row,column=0,columnspan=2,sticky="w",pady=(12,5))
    label(1,"1    Выберите исходник для сборки или игровую карту для снятия UMS.")
    selected=tk.StringVar()
    ident=tk.StringVar()
    slots=tk.StringVar()
    full=tk.BooleanVar(value=True)
    state=tk.StringVar(value="Копия появится рядом с исходной картой. Устанавливать мод отдельно не нужно.")
    path=ttk.Entry(panel,textvariable=selected)
    path.grid(row=2,column=0,sticky="ew",padx=(0,8))
    local_mods = []
    mod_label = tk.StringVar(value="Дополнительные моды не выбраны")
    def select_mods():
        paths = filedialog.askopenfilenames(parent=root, title="Локальные моды из папки Mods StarCraft II",
                                             filetypes=[("StarCraft II", "*.SC2Mod")])
        if paths:
            local_mods[:] = paths
            names = ", ".join(Path(p).name for p in paths)
            mod_label.set(names if len(names) <= 56 else names[:53] + "…")
    def clear_mods():
        local_mods.clear()
        mod_label.set("Дополнительные моды не выбраны")
    def choose():
        value=filedialog.askopenfilename(parent=root,title="Карта или файл из папки компонентов",
            filetypes=[("StarCraft II","*.SC2Map *.SC2Components"),("Все файлы","*.*")])
        if not value: return
        src=Path(value)
        if src.name.lower()=="componentlist.sc2components": src=src.parent
        clear_mods()
        try:
            project=edit_manifest(src)
        except (ValueError,OSError) as exc:
            state.set(str(exc))
            return
        ident.set(project["id"] if project else default_id(src))
        selected.set(str(src))
        slots.set("")
        if src.is_dir():
            try: slots.set(", ".join(map(str,bind.player_slots(src))))
            except ValueError: pass
        if project and project.get("players"):
            slots.set(", ".join(map(str,project["players"])))
        state.set("Правки из Edit попадут в новую игровую копию. При необходимости снова выберите локальные моды." if project else "Готово к подготовке. Оставьте настройки ниже без изменений для первой карты.")
    browse=ttk.Button(panel,text="Выбрать карту",command=choose)
    browse.grid(row=2,column=1,sticky="ew")
    label(3,"2    Имя банка и слоты игроков определяются автоматически.")
    options=ttk.Frame(panel)
    options.grid(row=4,column=0,columnspan=2,sticky="ew")
    options.columnconfigure(1,weight=1)
    ttk.Label(options,text="ID карты").grid(row=0,column=0,padx=(0,8))
    key=ttk.Entry(options,textvariable=ident)
    key.grid(row=0,column=1,sticky="ew")
    ttk.Label(options,text="Игроки").grid(row=0,column=2,padx=10)
    seats=ttk.Entry(options,textvariable=slots,width=16)
    seats.grid(row=0,column=3)
    check=ttk.Checkbutton(panel,variable=full,text="Expanded   •   подключить сценарий, ожидания и интерфейс")
    check.grid(row=5,column=0,columnspan=2,sticky="w",pady=(16,8))
    assets = ttk.Frame(panel)
    assets.grid(row=6,column=0,columnspan=2,sticky="ew",pady=6)
    assets.columnconfigure(1,weight=1)
    pick_mods=ttk.Button(assets,text="Моды из Mods…",command=select_mods)
    pick_mods.grid(row=0,column=0)
    ttk.Label(assets,textvariable=mod_label,wraplength=345).grid(row=0,column=1,padx=10,sticky="w")
    reset_mods=ttk.Button(assets,text="Сбросить",command=clear_mods)
    reset_mods.grid(row=0,column=2)
    label(7,"3    UMS встраивается в копию. Выбранные моды должны оставаться в папке Mods у каждого игрока.")
    result=queue.Queue()
    removing = False
    def task(src,mid,players,extended,mods,backup):
        if backup:
            try:
                result.put(remove_ums(src,backup))
            except Exception as exc:
                result.put(exc)
            return
        try:
            values=[int(n.strip()) for n in players.split(",")] if players.strip() else None
            result.put(prepare(src,mid,values,extended,local_mods=mods))
        except Exception as exc:
            result.put(exc)
    def finish():
        try: answer=result.get_nowait()
        except queue.Empty:
            root.after(100,finish)
            return
        progress.stop()
        for item in controls: item.configure(state="normal")
        if removing:
            if isinstance(answer,Exception):
                state.set("Не удалось снять UMS. " + str(answer))
            else:
                state.set("Готова копия без UMS. Откройте её в редакторе через ComponentList.SC2Components.\n"+str(answer))
                edit_button.configure(state="normal", command=lambda:os.startfile(str(answer)))
            return
        if isinstance(answer,Exception):
            state.set("Копия не создана. Проверьте исходник и номера игроков. Для архивов попробуйте сохранить карту как SC2Components.\n"+str(answer))
            return
        if full.get():
            src = Path(selected.get()).resolve()
            if src.name.lower()=="componentlist.sc2components": src=src.parent
            author = src if edit_manifest(src) else author_folder(answer)
            state.set(f"Редактируйте {author.name} и снова выберите её в мастере. Для игры откройте {answer.name} и нажмите Ctrl+F9.")
            edit_button.configure(state="normal",command=lambda:os.startfile(str(author)))
        else:
            state.set("Готово! Откройте ComponentList.SC2Components в созданной папке через редактор и нажмите Ctrl+F9.\n"+str(answer))
        reveal.configure(state="normal",command=lambda:os.startfile(str(answer)))
    def start(remove=False):
        nonlocal removing
        if not selected.get().strip():
            choose()
            if not selected.get(): return
        backup = None
        if remove:
            source = Path(selected.get().strip())
            if source.name.lower()=="componentlist.sc2components":
                source = source.parent
            backup = undo_path(source)
            if not backup.is_file():
                backup = filedialog.askopenfilename(parent=root, title="Файл возврата этой сборки",
                    initialdir=str(source.parent),filetypes=[("UMS","*.ums-undo.zip")])
                if not backup:
                    state.set("Для снятия UMS нужен файл возврата этой сборки. Если его нет, откройте исходник Edit.")
                    return
        removing = remove
        for item in controls+[reveal,edit_button]: item.configure(state="disabled")
        state.set("Проверка компонентов и снятие UMS…" if remove else "Подготовка копии и проверка привязок…")
        progress.start(12)
        threading.Thread(target=task,args=(selected.get().strip(),ident.get().strip(),slots.get(),full.get(),tuple(local_mods),backup)).start()
        root.after(100,finish)
    go=ttk.Button(panel,text="Создать копию с UMS",style="Go.TButton",command=start)
    go.grid(row=8,column=0,sticky="ew",padx=(0,8))
    outputs=ttk.Frame(panel)
    outputs.grid(row=8,column=1,sticky="ew")
    edit_button=ttk.Button(outputs,text="Исходник",state="disabled")
    edit_button.pack(side="left")
    reveal=ttk.Button(outputs,text="Для игры",state="disabled")
    reveal.pack(side="left")
    undo_button=ttk.Button(panel,text="Снять UMS",command=lambda:start(True))
    undo_button.grid(row=11,column=0,sticky="w",pady=(10,0))
    ttk.Label(panel,text="Для возврата сохраните рядом с картой файл .ums-undo.zip.",
              wraplength=320,foreground="#a7cadb").grid(row=11,column=1,sticky="w",pady=(10,0))
    controls=[path,browse,key,seats,check,pick_mods,reset_mods,go,undo_button]
    progress=ttk.Progressbar(panel,mode="indeterminate")
    progress.grid(row=9,column=0,columnspan=2,sticky="ew",pady=12)
    ttk.Label(panel,textvariable=state,wraplength=600,foreground="#71d5c4").grid(row=10,column=0,columnspan=2,sticky="w")
    if smoke:
        root.withdraw()
        root.update_idletasks()
        root.destroy()
    else:
        root.mainloop()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    operation=parser.add_mutually_exclusive_group()
    operation.add_argument("--prepare",type=Path)
    operation.add_argument("--remove",type=Path,help="Create a clean copy without UMS using the matching .ums-undo.zip")
    parser.add_argument("--backup",type=Path,help="Recovery archive for a renamed or packed game map")
    parser.add_argument("--smoke",action="store_true")
    parser.add_argument("--basic",action="store_true")
    parser.add_argument("--id",default="")
    parser.add_argument("--dependency",type=Path,action="append",default=[])
    parser.add_argument("--local-mod",type=Path,action="append",default=[],
                        help="Link an installed SC2Mod under StarCraft II/Mods in the copy. Repeat for multiple mods.")
    args=parser.parse_args()
    if args.backup and not args.remove:
        parser.error("--backup requires --remove")
    if args.prepare or args.remove:
        try:
            if args.remove:
                print(remove_ums(args.remove,args.backup))
            else:
                print(prepare(args.prepare,args.id,expanded=not args.basic,dependencies=args.dependency,local_mods=args.local_mod))
        except (ValueError,OSError,ET.ParseError) as error:
            # A windowed PyInstaller build must not wait for a modal error
            # dialog when invoked non-interactively by a build script.
            if sys.stderr is not None:
                print(error,file=sys.stderr)
            raise SystemExit(2) from None
    else: window(args.smoke)
