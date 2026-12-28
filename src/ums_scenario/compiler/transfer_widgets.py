"""Emit UI object reconstruction and per-viewer property transfers."""
from . import image_pairs, player_images
from .window_templates import guarded_constructor
from ..analysis.ui_graph import grid_key
from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy


def prepare(plan, ui, world, output, path, t, loops, key, v):
    """Recreate parents and children before reapplying sampled properties."""
    if t == "Control":
        stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},false); }}"
        if path in ui.children:
            parent = ui.children[path][0]
            if parent in plan.conflicts:
                parent = "@global@" + parent
            child_factory = "UMSX_Child" + binding_key(path, "Control")
            verify_image=""
            if path in ui.staged:
                suffix=ui.staged[path][0].removeprefix("staged_").capitalize()
                verify_image=f" UMSX_CheckStartup{suffix}47(k,{v});"
            # 0 = older snapshot without a presence record. Do not
            # interpret a missing field as an instruction to destroy.
            stmt = (" ".join(line.strip() for line in galaxy("ChildPrepare").splitlines())
                    .replace("@child",v).replace("@parent",parent).replace("@factory",child_factory)
                    .replace("@restore",stmt).replace("@verify",verify_image))
            if path in ui.graph.inherited_labels:
                stmt=(f'{v}=UMSF49_ResetLabel(k,{v},{parent}); '
                      'if (DataTableGetString(true,"UMS.VerifyError")!="") { return; } ' + stmt)
        if path in ui.image_recipes:
            from ..analysis.ui_factory import worker_transfer
            stmt = worker_transfer(v, ui.image_recipes[path])
        if path in ui.frames:
            if path in ui.transparent:
                stmt=f"UMSF49_RestoreTransparent(k,{v});"
                output.report.append(f"TransparentLayout49\tControl\t{path}\tInherited zero opacity")
            choices = []
            for indices, kind, layout in ui.frames[path]:
                condition = " && ".join(f"i{j}=={value}" for j, value in enumerate(indices) if value!="*")
                # An ID may be positive again but now identify a different
                # stock frame. A missing path is also an unverified handle.
                recorded = f'"UMS.xml."+IntToString({v})'
                hookup = (
                    f'if ({v}<=0 || !DataTableValueExists(true,{recorded}) || '
                    f'DataTableGetString(true,{recorded})!={layout}) {{ '
                    f'{v}=UMSX_DialogControlHookupStandard({kind},{layout}); }}'
                )
                choices.append(f"if ({condition}) {{ {hookup} }}" if condition else hookup)
                output.report.append(f"LayoutBinding\t{kind}\t{path}\t{condition} {layout}")
            stmt = (
                f'if (UMS_LoadBool(k+"Live")) {{ {" ".join(choices)} '
                f'if ({v}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Layout binding missing "+k); }} '
                f'else {{ {stmt} }} }} '
                f'else {{ {v}=c_invalidDialogControlId; }}'
            )
    elif t == "timer":
        stmt = f"UMSX_Timer(k,{v},false);"
        if path in world.private_timers:
            stmt = f"if ({v}==null && UMS_LoadInt(k)==1) {{ {v}=TimerCreate(); }} " + stmt
        if path in world.retire_timers:
            stmt = (f"if (UMS_LoadInt(k)==-1 && {v}!=null) {{ UMSX_RetirePrivateTimer({v}); {v}=null; }} "
                    "else " + stmt)
    elif t == "TimerWindow" and path in world.direct_windows:
        owner = world.direct_windows[path][0]
        params = ",".join(world.direct_windows[path])
        stmt = (f'if (UMS_LoadBool(k+"Live")) {{ '
                f'if ({v}<=0 && {owner}!=null) {{ {v}=TimerWindowCreate({params}); }} '
                f'else if ({v}>0 && {owner}!=null) {{ TimerWindowSetTimer({v},{owner}); }} '
                f'}} else if ({v}>0) {{ TimerWindowDestroy({v}); {v}=0; }}')
    elif t=="Dialog" and path in ui.seat_pairs:
        stmt = player_images.emit(ui.seat_pairs,path,False)
    elif t == "Dialog" and path in ui.paired:
        stmt = image_pairs.emit(path,ui.paired[path],v,plan.conflicts,False)
    elif t == "Dialog" and path in ui.graph.windows:
        stmt = f'if ({v}<=0 && UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_ResolveWindow(k,{v}); }}'
        if path in ui.graph.atomic_windows:
            axis = "i0" if loops else ""
            stmt += f' else if (!UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_Retire{key}({axis}); }}'
    elif t == "Dialog" and path in ui.graph.image_windows:
        # Replaying the whole builder would create siblings beyond the saved Wait.
        stmt = (f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {v}=UMSF50_ImageWindow(k,{v}); }} '
                f'else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}')
    elif t == "Dialog" and path in ui.builders:
        index = "i0" if "[i0]" in path else ""
        stmt = f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ UMSX_UI{key}({index}); }}'
        if path in ui.private:
            stmt += f' else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}'
        if path in ui.graph.art_history:
            stmt = f'if (!UMSF49_ArtPrepare{key}()) {{ return; }} ' + stmt
        if path in ui.reset_parents:
            stmt += f' if (UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_ResetSuffix{key}(); }}'
    elif t == "TimerWindow" and world.windows.get(shape(path)):
        stmt = (f'if (UMS_LoadBool(k+"Live") && {v}>0 && UMS_LoadInt(k+"WindowBorder")==0 '
                f'&& UMSX_WindowBorder({v})!=0) {{ TimerWindowDestroy({v}); {v}=0; }} '
                f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {guarded_constructor(world.windows[shape(path)],v)} }}')
    else:
        stmt = ""
    if t == "TimerWindow" and shape(path) in world.owned_windows:
        stmt += f' else if (!UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_RetireWindow(k,{v}); }}'
    elif t in ("Dialog", "TimerWindow") and path not in ui.paired and path not in ui.seat_pairs:
        hide = "DialogSetVisible" if t == "Dialog" else "TimerWindowShow"
        stmt += f' if (!UMS_LoadBool(k+"Live") && {v}>0) {{ {hide}({v},PlayerGroupAll(),false); }}'
    return stmt


def control(lines, plan, ui, output, path, loops, key, v, save):
    # List contents must exist before the ordinary selection pass.
    # Prepare has already replayed the writes. Do not clear the selection again.
    stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},true); }}" if save else ""
    if save and path in ui.graph.journal_lists:
        stmt = f'if (!{ui.graph.journal_lists[path]}0)) {{ return; }} ' + stmt
    if save and path in ui.external_layouts:
        _, kind, layout = next(iter(ui.frames[path]))
        stmt = f"if (!UMSF49_SaveLayout(k,{v},{kind},{layout})) {{ return; }}"
        output.report.append(f"ExternalLayout49\t{kind}\t{path}\t{layout}")
    if save and path in ui.position_panels:
        layout, sized, *control = ui.position_panels[path]
        probe = "UMSF49_ButtonState" if control else ("UMSF49_SizedPanel" if sized else "UMSF48_PanelState")
        if control == ["native"]:
            probe = "UMSF50_NativePanel"
        panel = f'{probe}("{key}",{v},{layout},'
        output.checks.append(f'        if (!{panel}1)) {{ return false; }}')
        output.stock_checks.append(f'    if (!{panel}2)) {{ return false; }}')
    if save and path in ui.positioned:
        output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
        output.stock_checks.append(lines[-1])
        if path in ui.children:
            owner = ui.children[path][0]
            if owner in plan.conflicts:
                owner = "@global@" + owner
            output.stock_checks.append(
                f"    if (!UMSF48_CheckChildBinding(k,{v},{owner})) {{ return false; }}")
        output.stock_checks.append(f"    UMSX_CheckStock47(k,{v});")
        if path in ui.graph.cursor_owners:
            owner = ui.graph.cursor_owners[path]
            stamp = binding_key(owner, "Dialog")
            if owner in plan.conflicts:
                owner = "@global@" + owner
            output.stock_checks.append(
                f'    if (!UMSF49_CursorOwner(k,"{stamp}",{v},{owner},2)) {{ return false; }}')
        if path in ui.graph.built:
            native, owner, codec = ui.graph.built[path]
            if owner in plan.conflicts:
                owner = "@global@" + owner
            projected = str(codec == "Raw48").lower()
            output.stock_checks.append(
                f"    if (!UMSF49_Built(k,{v},{owner},{native},false,{projected})) {{ return false; }}")
            if path in ui.graph.grid_anchors:
                sibling = ui.graph.grid_anchors[path]
                output.stock_checks.append(
                    f'    if (!UMSF49_GridAnchor(k,{grid_key(sibling)},{sibling},false)) {{ return false; }}')
            if path in ui.graph.builder_anchors:
                sibling = ui.graph.builder_anchors[path]
                stamp = binding_key(sibling, "Control")
                if sibling in plan.conflicts:
                    sibling = "@global@" + sibling
                output.stock_checks.append(
                    f'    if (!UMSF49_BuilderAnchor(k,"{stamp}",{sibling},false)) {{ return false; }}')
        if path in ui.graph.named_anchors:
            sibling, limit = ui.graph.named_anchors[path]
            output.stock_checks.append(
                f'    if (!UMSF49_NamedAnchor(k,{grid_key(sibling)},{v},false,i0<{limit})) {{ return false; }}')
        if path in ui.graph.profiles:
            owner = ui.live_links[path]
            if owner in plan.conflicts:
                owner = "@global@" + owner
            if path in ui.graph.fixed_meters:
                output.stock_checks.append(
                    f"    if (!UMSF50_FixedMeter(k,{v},i0,{ui.graph.fixed_meters[path]},false)) {{ return false; }}")
            guard = "UMSF50_Meter" if ui.raw_controls[path]=="c_triggerControlTypeProgressBar" else "UMSF49_GraphControl"
            output.stock_checks.append(
                f"    if (!{guard}(k,{v},{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
        if path in ui.graph.scalar_hosts:
            from .layout_groups import emit_checks
            emit_checks(output, path, ui.graph.scalar_hosts[path], plan.conflicts)
        if path in ui.graph.panel_routes:
            panel, layout = ui.graph.panel_routes[path]
            target = binding_key(panel, "Control")
            output.stock_checks.append(
                f'    if (!UMSF49_PanelAnchor(k,"{target}",{panel},{layout},false)) {{ return false; }}')
        if path in ui.graph.samples:
            output.stock_checks.append(
                f"    if (!UMSF49_SampleRecord(k,{v},{ui.raw_controls[path]},{ui.graph.samples[path]},false)) {{ return false; }}")
        if path in ui.decorations:
            owner = ui.live_links[path]
            if owner in plan.conflicts:
                owner = "@global@" + owner
            output.stock_checks.append(
                f"    if (!UMSF49_Decoration(k,{v},{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
        if path in ui.displaced:
            output.stock_checks.append("    UMSF48_CheckPreviousLayout(k);")
            if path in ui.graph.profiles:
                output.stock_checks.append(
                    f"    if (!UMSF49_GraphHistory(k,{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
        output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
        stmt = f'if ({v}>0) {{ UMSX_StockPosition47({v}); }} ' + stmt
    if save and path in ui.children:
        parent = ui.children[path][0]
        parent_key = binding_key(parent, "Dialog")
        output.checks.append(f'        if (!UMSF48_CheckChildRecord("{key}","{parent_key}")) {{ return false; }}')
        if path in ui.graph.scroll_labels:
            # Synthetic scroll fields have never used the legacy
            # zero-state codec. A missing marker is corruption.
            output.checks.append(
                f'        if (UMS_LoadInt("{key}Child")==0) {{ DataTableSetString(true,"UMS.Block","Missing scroll state {key}"); return false; }}')
        if path in ui.graph.built:
            native = ui.graph.built[path][0]
            output.checks.append(f'        if (!UMSF49_Built("{key}",0,0,{native},true,false)) {{ return false; }}')
            if path in ui.graph.builder_anchors:
                stamp = binding_key(ui.graph.builder_anchors[path], "Control")
                output.checks.append(
                    f'        if (!UMSF49_BuilderAnchor("{key}","{stamp}",0,true)) {{ return false; }}')
        output.report.append(f"ChildPresence48\tControl\t{path}\t{parent}")
        if path in ui.graph.builder_lists:
            native = ui.graph.builder_lists[path][0]
            stmt = f'if ({v}>0) {{ UMSF50_ListCapture(k,{v},{native}); }} ' + stmt
        if parent in plan.conflicts:
            parent = "@global@" + parent
        stmt = (f'if ({v}>0 && ({parent}<=0 || DialogControlGetDialog({v})!={parent})) {{ '
                f'DataTableSetString(true,"UMS.Block","Control parent mismatch "+k); return; }} '
                f'if ({v}>0) {{ UMS_SaveInt(k+"Child",2); }} '
                f'else {{ UMS_SaveInt(k+"Child",1); }} ') + stmt
    if save and (path in ui.frames or path in ui.image_recipes):
        stmt = f'UMS_SaveBool(k+"Live",{v}>0); ' + stmt
        if path in ui.surface_plans:
            layout, mode = ui.surface_plans[path]
            probe = f'UMSF50_PanelSurface("{key}",{v},{layout},{mode},'
            stmt = f'if (!{probe}0)) {{ return; }} ' + stmt
            output.checks.append(f'        if (!{probe}1)) {{ return false; }}')
            output.stock_checks.append(f'    if (!{probe}2)) {{ return false; }}')
        if path in ui.passive:
            probe=f'UMSF49_PassiveLayout("{key}",{v},{kind},{layout},'
            stmt+=f' if (!{probe}0)) {{ return; }}'
            output.checks.append(f'        if (!{probe}1)) {{ return false; }}')
            output.stock_checks.append(f'    if (!{probe}2)) {{ return false; }}')
            output.report.append(f"PassiveLayout49\t{kind}\t{path}\t{layout}")
    if save and path in ui.position_panels:
        stmt = f'if (!{panel}0)) {{ return; }} ' + stmt
    if save and path in ui.graph.stock_slots:
        method=ui.graph.stock_slots[path].symbol(path)
        stmt = f'if (!{method}(k,{v},i0,0)) {{ return; }} ' + stmt
    if save and path in ui.image_recipes:
        from ..analysis.ui_factory import worker_transfer
        stmt = worker_transfer(v, ui.image_recipes[path], stmt)
    return stmt


def window(plan, ui, output, path, t, loops, key, v, pad, action):
    save = action == "Save"
    if action == "Restore" and t == "Dialog" and path in ui.paired:
        stmt = image_pairs.readback(path,ui.paired[path],v,plan.conflicts)
    elif action == "Restore" and t == "Dialog" and path in ui.seat_pairs:
        modal = ui.seat_pairs[path][1][-1]
        stmt = f'if (!UMSF48_PlayerPanel(k,{modal},{v},true)) {{ return; }}'
    elif action == "Restore" and t == "Dialog" and path in ui.graph.builder_surfaces:
        stmt = f'if (!UMSF50_BuilderSurface(k,{v},false)) {{ return; }}'
        if path in ui.graph.parked_windows:
            stmt += (f' if (!UMS_LoadBool(k+"Live") && {v}!=c_invalidDialogId) {{ '
                     'DataTableSetString(true,"UMS.VerifyError","Future parked window "+k); return; }')
        for member in ui.graph.conditional_children.get(path, ()):
            stmt += f' if (!UMSF50_ConditionalPair(k,{v},{member},false)) {{ return; }}'
    elif action == "Restore" and t == "Dialog" and path in ui.graph.private_windows:
        stmt = f'if (!UMSF49_PrivateWindow(k,{v})) {{ return; }}'
        if path in ui.graph.art_history:
            stmt += f' if (!UMSF49_ArtHistory(k,2,{v})) {{ return; }}'
            if len(ui.graph.art_history)>1 and path==min(ui.graph.art_history):
                stmt += " if (!UMSF49_ArtOrder(2)) { return; }"
    elif action == "Restore" and t == "Dialog" and path in ui.graph.fixed_cells:
        cell,_ = ui.graph.fixed_cells[path]
        stmt = (f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }} '
                f'if (!UMSF49_FixedCell(k,{v},i0=={cell},false)) {{ return; }}')
    elif action == "Restore" and t == "Dialog" and path in ui.graph.fixed_windows:
        stmt = (f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }} '
                f'if (!UMSF49_FixedSurface(k,{v},false)) {{ return; }}')
    elif action == "Restore" and t == "Dialog" and path in ui.graph.windows:
        stmt = f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }}'
        if path in ui.graph.atomic_windows:
            stmt += f' if (!UMSF49_FixedCell(k,{v},UMS_LoadBool(k+"Live"),false)) {{ return; }}'
    elif plan.expanded and save and t == "Dialog":
        stmt = f'UMS_SaveBool(k+"Live",{v}>0);'
        if path in ui.graph.atomic_windows:
            from .atomic_windows import capture_family
            stmt += capture_family(output.checks, key, v, ui.graph.atomic_windows[path], loops,
                                   ui.graph.once_windows.get(path))
        if path in ui.graph.fixed_cells:
            cell,size = ui.graph.fixed_cells[path]
            output.checks.append(f'    i0=0; while (i0<{size}) {{ '
                                 f'if (!UMSF49_FixedCell("{key}_"+IntToString(i0),{v},i0=={cell},true)) {{ return false; }} '
                                 f'i0+=1; }}')
        elif path in ui.graph.fixed_windows:
            output.checks.append(f'    if (!UMSF49_FixedSurface("{key}",0,true)) {{ return false; }}')
        if path in ui.seat_pairs:
            stmt += player_images.emit(ui.seat_pairs,path,True)
        if path in ui.paired:
            stmt += image_pairs.emit(path,ui.paired[path],v,plan.conflicts,True)
        if path in ui.graph.private_windows:
            if not ui.graph.private_windows[path]:
                output.checks.append(f'    if (!UMSF49_ArtRecord("{key}")) {{ return false; }}')
                if path in ui.graph.art_history:
                    output.checks.append(f'    if (!UMSF49_ArtHistory("{key}",1,0)) {{ return false; }}')
            previous=None
            for member in ui.graph.private_windows[path]:
                child_key=binding_key(member,"Control")
                output.checks.append(f'    if (!UMSF49_PrivateRecord("{key}","{child_key}")) {{ return false; }}')
                if previous:
                    output.checks.append(f'    if (!UMSF49_PrivateOrder("{previous}","{child_key}")) {{ return false; }}')
                previous=child_key
        for member in ui.graph.conditional_children.get(path, ()):
            stmt += f' if (!UMSF50_ConditionalPair(k,{v},{member},true)) {{ return; }}'
        if path in ui.private:
            stmt += f' if ({v}<=0) {{ UMS_SaveInt(k+"Life",1); }} else {{ UMS_SaveInt(k+"Life",2); }}'
            if path in ui.graph.art_history:
                stmt += " if (!UMSF49_ArtHistory(k,0,0)) { return; }"
                if len(ui.graph.art_history)>1 and path==min(ui.graph.art_history):
                    stmt += " if (!UMSF49_ArtOrder(0)) { return; }"
    else:
        # Detach cleared slots once. Registering every empty index would
        # fill the runtime registry on sparse dialog/control arrays.
        track = " UMSW_Track(k,@field);" if plan.index_controls and t=="Control" and action=="Refresh" else ""
        stmt = (galaxy("RefreshUI").strip().replace("@track",track)
                .replace("@kind",t).replace("@field",v).replace("\n","\n"+pad))
    return stmt
