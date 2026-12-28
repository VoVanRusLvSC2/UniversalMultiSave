"""Windows UI. Tk is accessed only by the main thread."""
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import tkinter as tk
from tkinter import filedialog, messagebox
import scenario_bind as bind

from map_io.archive import has_runtime
from ums_scenario.outputs import records, recovery, storage, store_file

BG, PANEL, FG, DIM, GREEN, ERROR = "#111318", "#1B1E25", "#F1F3F6", "#9299A8", "#58D6B2", "#F17474"


def launch(prepare, remove, stage, manifest, author_folder, smoke, initial=None):
    if os.name=="nt":
        import ctypes
        ctypes.windll.user32.SetProcessDPIAware()
    try:
        from tkinterdnd2 import TkinterDnD, DND_FILES
        root = TkinterDnD.Tk()
        drop = True
    except ImportError:
        root = tk.Tk()
        drop = False
    root.title("Universal Multi Save")
    root.configure(bg=BG)
    scale = max(1, root.winfo_fpixels("1i")/96)
    def px(n):
        return round(n*scale)
    root.geometry(f"{px(760)}x{px(560)}")
    root.minsize(px(650), px(530))
    root.option_add("*Font", "{Segoe UI Variable} 10")
    panel = tk.Frame(root,bg=BG)
    panel.pack(fill="both",expand=True,padx=px(34),pady=px(22))
    def row(parent=panel):
        f=tk.Frame(parent,bg=BG)
        f.pack(fill="x")
        return f
    def label(parent,text,color=FG,size=10,bold=False):
        return tk.Label(parent,bg=parent["bg"],fg=color,text=text,anchor="w",
                        font=("Segoe UI Variable",size,"bold" if bold else "normal"))
    def button(parent,text,command,primary=False):
        return tk.Button(parent,text=text,command=command,bg=GREEN if primary else parent["bg"],
                         fg=BG if primary else FG,activebackground="#84E4C9" if primary else "#303743",
                         activeforeground=BG if primary else FG,relief="flat",bd=0,highlightthickness=0,
                         cursor="hand2",padx=px(10),pady=px(7),disabledforeground="#686F7E")
    header=row()
    label(header,"Universal Multi Save",FG,17,True).pack(side="left")
    label(header,"1.0 Preview 2",GREEN).pack(side="right")
    label(panel,"Add checkpoint saving to your StarCraft II map.",DIM).pack(fill="x",pady=(0,px(16)))
    src=tk.StringVar()
    bank=tk.StringVar()
    slots=tk.StringVar()
    expanded=tk.BooleanVar(value=True)
    mods=[]
    messages=queue.Queue()
    cancel=threading.Event()
    publishing=threading.Event()
    busy=False
    history=Path(os.getenv("LOCALAPPDATA",Path.home()))/"UniversalMultiSave"/"recent.json"
    try:
        recent=json.loads(history.read_text("utf8"))
        if not isinstance(recent,list) or not all(isinstance(s,str) for s in recent):
            recent=[]
    except (OSError,ValueError):
        recent=[]
    def remember():
        try:
            history.parent.mkdir(parents=True,exist_ok=True)
            history.write_text(json.dumps(recent[:6]),"utf8")
        except OSError:
            pass
    def choose(path, remove_only=False):
        if busy or not path:
            return
        path=Path(path)
        if path.name.lower()=="componentlist.sc2components":
            path=path.parent
        src.set(str(path))
        bank.set("")
        slots.set("")
        mods.clear()
        modbutton.config(text="Add mods")
        title.config(text=path.name if len(path.name)<54 else path.name[:46]+"…"+path.suffix)
        status.config(text="Choose an action or adjust settings before building.",fg=DIM)
        clear_links()
        refresh()
        if remove_only:
            start("remove")
        elif not advanced.winfo_manager():
            if has_runtime(path):
                status.config(text="UMS copy selected. Remove UMS creates a separate clean map.",fg=GREEN)
                offer_backup(path)
                return
            expanded.set(True)
            start("build")
    def browse():
        if not busy:
            choose(filedialog.askopenfilename(filetypes=[("StarCraft II","*.SC2Map *.SC2Components")]))
    def dropped(event):
        paths=root.tk.splitlist(event.data)
        if not busy:
            if len(paths)==1:
                choose(paths[0])
            else:
                status.config(text="Drop one map at a time.",fg=ERROR)
        return "copy"
    def recent_menu():
        menu=tk.Menu(root,tearoff=False,bg=PANEL,fg=FG)
        for path in recent:
            menu.add_command(label=path,command=lambda p=path:choose(p))
        menu.add_command(label="Clear recent projects",command=lambda:(recent.clear(),remember()))
        menu.tk_popup(root.winfo_pointerx(),root.winfo_pointery())
    heading=row()
    label(heading,"Map",FG,11,True).pack(side="left")
    button(heading,"Recent projects",recent_menu).pack(side="right")
    box=tk.Frame(panel,bg=PANEL)
    box.pack(fill="both",expand=True,pady=(0,px(6)))
    center=tk.Frame(box,bg=PANEL)
    center.place(relx=.5,rely=.5,anchor="center")
    title=label(center,"Drop your map here" if drop else "Choose your map",FG,13,True)
    title.pack()
    label(center,".SC2Map  /  SC2Components",DIM).pack(pady=px(6))
    for widget in (box,center,*center.winfo_children()):
        widget.configure(cursor="hand2")
        widget.bind("<Button-1>",lambda e:browse())
        if drop:
            widget.drop_target_register(DND_FILES)
            widget.dnd_bind("<<Drop>>",dropped)
    options=row()
    label(options,"Your original stays unchanged.",DIM).pack(side="left")
    advanced=tk.Frame(panel,bg=BG)
    fields=row(advanced)
    def primary():
        if advanced.winfo_manager() and src.get():
            start("build")
        else:
            browse()
    def refresh():
        manual=bool(advanced.winfo_manager())
        build.config(text="Build map" if manual and src.get() else "Browse files" if manual else "Choose map and build")
        if manual:
            analyze.pack(side="left")
        else:
            analyze.pack_forget()
    def toggle():
        if busy:
            return
        if advanced.winfo_manager():
            advanced.pack_forget()
            toggle_button.config(text="›  Advanced settings")
        else:
            advanced.pack(fill="x",before=status)
            toggle_button.config(text="⌄  Advanced settings")
        refresh()
        status.config(text="Choose a map, then select an action." if advanced.winfo_manager()
                      else "Drop a map to build a playable copy next to the original.",fg=DIM)
    toggle_button=button(options,"›  Advanced settings",toggle)
    toggle_button.pack(side="right")
    for caption,value in (("Bank ID",bank),("Player slots",slots)):
        label(fields,caption,DIM).pack(side="left",padx=4)
        tk.Entry(fields,textvariable=value,width=14,bg=PANEL,fg=FG,
                 insertbackground=GREEN,relief="flat").pack(side="left",ipady=5)
    def add_mods():
        paths=filedialog.askopenfilenames(filetypes=[("Mods","*.SC2Mod")])
        if paths:
            mods[:]=[Path(p) for p in paths]
            modbutton.config(text=f"{len(mods)} mods")
    modbutton=button(fields,"Add mods",add_mods)
    modbutton.pack(side="left")
    button(fields,"Clear",lambda:(mods.clear(),modbutton.config(text="Add mods"))).pack(side="right")
    tk.Checkbutton(advanced,text="Expanded scenario support",variable=expanded,
                   bg=BG,fg=FG,activebackground=BG,activeforeground=GREEN,
                   selectcolor=PANEL,highlightthickness=0).pack(anchor="w")
    status=label(panel,"Drop a map to build a playable copy next to the original.",DIM)
    status.config(wraplength=px(610),justify="left")
    status.pack(fill="x",pady=px(9))
    def worker(mode,source,mid,ids,full,assets,backup):
        def progress(text):
            if text=="Publishing files":
                publishing.set()
            if cancel.is_set():
                raise InterruptedError("Cancelled before publication.")
            messages.put(("stage",text))
        try:
            progress("Reading map")
            if mode=="remove":
                publishing.set()
                target=remove(source,backup)
                result=("Clean copy created — "+target.name,target,None,None)
            elif mode=="analyze":
                with tempfile.TemporaryDirectory(dir=source.parent) as tmp:
                    folder=Path(tmp)/"Check.SC2Map"
                    stage(source,folder)
                    progress("Reading declarations and includes")
                    progress("Analyzing calls, waits and conversion risks")
                    staged=Path(tmp)/"analysis.json"
                    bind.analyze(folder,staged,audit_all=True)
                    report=json.loads(staged.read_text("utf-8-sig"))
                    info=report["audit"]
                    from .tree_view import write_tree
                    html = Path(tmp)/"tree.html"
                    docs = [{"file":p.relative_to(folder).as_posix(), "text":text,
                             "tree":report["syntaxTrees"][p.relative_to(folder).as_posix()]}
                            for p,text in bind.local_sources(folder)[0].items()]
                    write_tree(html,docs)
                    progress("Publishing files")
                    path=storage()/"reports"/(Path(tmp).name+".analysis.json")
                    store_file(staged,path)
                    store_file(html,path.with_suffix(".html"))
                    unknown=len(report["risks"])
                    result=(f'{info["functions"]} functions    /    {len(info["sites"]):,} calls    /    '
                            f'{len(info["waitingFunctions"])} may wait    /    {unknown} conversion risks',None,path.with_suffix(".html"),path)
            else:
                players=[int(x.strip()) for x in ids.split(",")] if ids else None
                target=prepare(source,mid,players,full,local_mods=assets,progress=progress)
                report=records(target)/"report.tsv"
                result=("Ready: "+target.name,target,None,report if report.is_file() else None)
            messages.put(("done",result))
        except Exception as exc:
            messages.put(("error",str(exc) or type(exc).__name__))
    def start(mode):
        nonlocal busy
        if busy:
            return
        if not src.get():
            status.config(text="Choose a map first.",fg=ERROR)
            return
        source=Path(src.get())
        backup=None
        if mode=="remove":
            if not messagebox.askokcancel("Remove UMS","Create a separate clean copy from the recovery archive?"):
                return
            backup=recovery(source)
            if not backup.is_file():
                backup=filedialog.askopenfilename(title="Choose the matching recovery ZIP",filetypes=[("Recovery archive","*.zip")])
                if not backup:
                    return
        busy=True
        status.config(text="Reading map…",fg=GREEN)
        build.config(text="Cancel",command=stop_job)
        cancel.clear()
        publishing.clear()
        clear_links()
        for widget in controls:
            widget.config(state="disabled")
        build.config(state="normal" if mode!="remove" else "disabled")
        threading.Thread(target=worker,args=(mode,source,bank.get().strip(),slots.get().strip(),
                         expanded.get(),tuple(mods),backup),daemon=True).start()
        root.after(100,poll)
    def stop_job():
        if not publishing.is_set():
            cancel.set()
            status.config(text="Cancelling at the next stage…",fg=DIM)
    build=button(panel,"Choose map and build",primary,True)
    build.pack(fill="x",ipady=px(4))
    bar=row()
    analyze=button(bar,"Analyze map",lambda:start("analyze"))
    analyze.pack(side="left")
    def select_ums():
        if src.get() and has_runtime(Path(src.get())):
            start("remove")
        else:
            choose(filedialog.askopenfilename(title="Select your UMS copy",
                   filetypes=[("UMS map","*.SC2Map *.SC2Components")]),remove_only=True)
    undo=button(bar,"Remove UMS",select_ums)
    undo.pack(side="right")
    controls=[toggle_button,analyze,undo]
    links=row()
    refresh()
    def reveal(path):
        try:
            subprocess.Popen(["explorer.exe", "/select,", str(path)])
        except OSError:
            status.config(text=f"Map saved in {path.parent}",fg=GREEN)
    def clear_links():
        for widget in links.winfo_children():
            widget.destroy()
    def offer_backup(game):
        def export():
            if busy:
                return
            try:
                backup = recovery(game)
                if not backup.is_file():
                    raise ValueError("No matching backup here. Export it on the PC that built the map.")
                path = filedialog.asksaveasfilename(title="Keep this file private", defaultextension=".zip",
                    filetypes=[("Recovery archive","*.zip")],initialfile=game.stem+".ums-undo.zip")
                if path:
                    if Path(path).suffix.casefold() != ".zip":
                        raise ValueError("Choose a .zip file for the backup.")
                    store_file(backup,Path(path))
                    status.config(text="Recovery ZIP exported. Keep it with your private backups.",fg=GREEN)
            except (OSError,ValueError) as error:
                messagebox.showerror("Export recovery ZIP",str(error))
        button(links,"Export recovery ZIP",export).pack(side="right")
    def poll():
        nonlocal busy
        while not messages.empty():
            kind,data=messages.get()
            if kind=="stage":
                if not cancel.is_set():
                    status.config(text=data+"…",fg=GREEN)
                if publishing.is_set():
                    build.config(state="disabled",text="Finishing…")
                continue
            busy=False
            build.config(state="normal",command=primary)
            refresh()
            for widget in controls:
                widget.config(state="normal")
            if kind=="error":
                status.config(text=data[:180],fg=ERROR)
                if len(data)>180:
                    messagebox.showerror("Map preparation",data)
                continue
            text,*targets=data
            status.config(text=text,fg=GREEN)
            recent[:]=[src.get()]+[p for p in recent if p!=src.get()][:5]
            remember()
            if targets[0] and targets[0].is_file() and not advanced.winfo_manager():
                reveal(targets[0])
            if targets[0] and has_runtime(targets[0]):
                offer_backup(targets[0])
            for caption,path in zip(("Show map in Explorer","Explore Galaxy tree","View report"),targets):
                if path:
                    button(links,caption,lambda p=path,game=targets[0]:reveal(p) if p==game and p.is_file() else os.startfile(p)).pack(side="left")
        if busy:
            root.after(100,poll)
    root.protocol("WM_DELETE_WINDOW",lambda:stop_job() if busy else root.destroy())
    if smoke:
        toggle()
        root.update_idletasks()
        root.destroy()
    else:
        if initial:
            root.after_idle(lambda:choose(initial))
        root.mainloop()
