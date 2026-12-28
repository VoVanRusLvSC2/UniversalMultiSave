"""Generation-aware transfer of retained controls, parent dialogs and UI grids."""
from ..presentation import binding_key
from ..templates import galaxy


def emit_samples(graph, lines, signature):
    if graph.samples or graph.registered_samples:
        lines.append(galaxy("StockSample49"))
    if graph.registered_samples:
        signature = (signature, "registered-samples50", sorted(graph.registered_samples.items()))
    if graph.samples:
        signature = (signature, "stock-samples49", sorted(graph.samples.items()))
    return signature


def variant_guard(children):
    # A branch may fall through, so allow zero or one published image.
    # Slots use 1 for empty and 2 for live. WidgetRecord checks each value.
    terms = [f'(UMS_LoadInt("{binding_key(child,"Control")}Slot47")-1)' for child in children]
    return galaxy("VariantGuard50").strip().replace("@count", "+".join(terms))


def emit_registered(plan, ui, output, path, t, v, loops, key, key_line, *,
                    save, repairs, indexed_repairs, grid_index):
    """Return one transfer statement and emit the matching preflight and readback."""
    if path in ui.unbound_cells:
        from .dialogs import vacant_slot
        stmt = vacant_slot(ui.unbound_cells[path], v, save, loops, key_line, output.checks)
        if save:
            output.report.append(f"VacantSlot48\t{t}\t{path}\t{ui.unbound_cells[path]}")
    elif path in ui.observed:
        stmt=f"UMSL47_Widget(k,{v},{str(t=='Control').lower()},{str(save).lower()});"
        if slot := ui.widget_slots.get(path):
            if save:
                output.report.append(slot.evidence(path))
            stmt = slot.guard(stmt, v, save)
        loop_child = ui.loop_children.get(path)
        if path in ui.rebuild or path in ui.scalar or loop_child:
            control=str(t=="Control").lower()
            release=f"UMSL47_DialogDestroy({v});"
            if loop_child:
                parent,lo,hi,args = loop_child
            else:
                parent,args = ui.scalar[path] if path in ui.scalar else ui.rebuild[path]
            sample = ui.graph.registered_samples.get(path)
            payload = plan.scripts.loop_payloads.get(path) if loop_child else None
            if save:
                from .dialogs import widget_check
                from .widget_factory import validate_snapshot
                private_image = path in plan.scripts.private_images and path in ui.factory_positions and path in ui.rebuild
                extra = validate_snapshot(args, require_image=private_image) if path in ui.rebuild else ""
                if path in ui.graph.registered:
                    native = ui.graph.registered[path][0]
                    extra += f" if (!UMSF49_Registered(k,0,0,{native},true)) {{ return false; }}"
                    if sample:
                        kind = native.removeprefix("c_triggerControlType")
                        output.report.append(f"RegisteredSample50\tControl\t{path}\t{kind}\t{sample}")
                        extra += (f' if (UMS_LoadInt(k+"Slot47")==2 && (UMS_LoadInt(k+"Raw48")==1 || '
                                  f'!UMSF49_SampleRecord(k,0,{native},{sample},true))) {{ return false; }}')
                if path in plan.scripts.variant_panels:
                    extra += variant_guard(plan.scripts.variant_panels[path])
                if path in ui.graph.registered_windows:
                    extra += " if (!UMSF49_WindowSurface(k,0,true)) { return false; }"
                    output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                    output.stock_checks.extend([key_line, f"    if (!UMSF49_WindowSurface(k,{v},false)) {{ return false; }}"])
                    output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                if path in ui.graph.relative_hosts:
                    host = ui.graph.relative_hosts[path]
                    host_key = binding_key(host, "Dialog")
                    extra += f' if (!UMSF50_RelativeHost(k,"{host_key}")) {{ return false; }}'
                    output.report.append(f"RelativeHost50\tDialog\t{path}\t{host}")
                if payload:
                    extra += validate_snapshot(("", (payload,), 0))
                    output.report.append(f"LoopPayload50\tControl\t{path}\t{payload}")
                if loop_child:
                    from .layer_rows import membership
                    extra=membership(parent, lo, hi, args) + extra
                widget_check(output.checks, path, parent, loops, key_line, extra, static_parent=bool(loop_child))
                output.report.append(f"WidgetPreflight\t{t}\t{path}\t{parent or '-'}")
            factory = "DialogCreate"
            params = ""
            if path in ui.rebuild:
                from .widget_factory import parameters
                factory, params = parameters(args)
            live = f"UMSL47_DialogLive({v})"
            verified = live
            create = f"{v}=DialogCreate({params}); if ({v}>0) {{ {v}=UMSL47_Claim(k,false,UMSL47_DialogLastCreated()); }}"
            if parent:
                if parent.split("[")[0].split(".")[0] in plan.conflicts:
                    parent="@global@"+parent
                live=f"UMSL47_ImageLive({v})"
                verified=f"UMSL47_ChildLive({v},{parent})"
                owner_live = f"UMSL47_DialogLive({parent})"
                if path in ui.rebuild:
                    # A different slot can reuse the same positive dialog ID.
                    # Only its current stamped owner may create or retire children.
                    owner_key = binding_key(ui.rebuild[path][0], "Dialog")
                    owner_slot = f'"{owner_key}"' + "".join('+"_"+IntToString(' + i + ")" for i, _ in loops)
                    owner_live = f"UMSL47_Owns({owner_slot},false,{parent}) && {owner_live}"
                    verified = f"({owner_live} && {verified})"
                create=(f"if ({owner_live}) {{ "
                        f"{v}={factory}({parent},{params}); "
                        f"if ({v}>0) {{ {v}=UMSL47_Claim(k,true,UMSL47_DialogControlLastCreated()); }} }}")
                release=f"UMSL47_ForgetControl({v}); UMSL47_DialogControlDestroy({v});"
            if loop_child:
                owner_key=binding_key(parent,"Dialog")
                guard=f'UMSL47_Owns("{owner_key}",false,{parent}) && UMSL47_DialogLive({parent})'
                verified=f"({guard} && {verified})"
                # Layered rows are owned by the parent projection. Never
                # append a missing image above its siblings.
                create = (f"if (i0>={lo} && i0<{hi} && {guard}) {{ {args} }}"
                          if isinstance(args, str) else "")
            if path in ui.scalar:
                create = f"UMSX_Scalar{key}();"
                if parent:
                    owner_key = binding_key(ui.scalar[path][0], "Dialog")
                    guard = f'UMSL47_Owns("{owner_key}",false,{parent}) && UMSL47_DialogLive({parent})'
                    verified = f"({guard} && {verified})"
                    create = f"if ({guard}) {{ {create} }}"
            if save and path in ui.factory_positions:
                # Both accesses need current ownership. A parent can be retired
                # during another family’s restore before the layout pass drains.
                output.position_links.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                ref_key=key_line.strip().removeprefix("k=").removesuffix(";")
                output.position_links.append(f"    if (UMSL47_Owns({ref_key},true,{v}) && {verified}) {{ UMSX_Key({ref_key},0,{v}); }} else {{ UMSX_Key({ref_key},0,0); }}")
                output.position_links.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                image_check = f" UMSX_CheckStartupImage47(k,{v});" if private_image else ""
                if path in ui.graph.registered:
                    native = ui.graph.registered[path][0]
                    image_check += f" if (!UMSF49_Registered(k,{v},{parent},{native},false)) {{ return false; }}"
                    if sample:
                        image_check += f" if (!UMSF49_SampleRecord(k,{v},{native},{sample},false)) {{ return false; }}"
                output.stock_checks.extend([
                    key_line,
                    f'    if (!UMSL48_OwnedReadback(k,{v},UMSL47_Owns(k,true,{v}) && {verified})) {{ return false; }}',
                    f'    if (UMS_LoadInt(k+"Slot47")==2) {{ UMSX_CheckStock47(k,{v});{image_check} }}',
                    '    if (DataTableGetString(true,"UMS.VerifyError")!="") { return false; }',
                ])
                output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                stmt=f"UMSX_StockPosition47({v}); " + stmt
            if save and (payload == "@artwork" or (path in ui.rebuild and (private_image or "@artwork" in args[1]))):
                stmt = f"UMSL48_CheckArtwork(k,{v}); " + stmt
            if save and path in ui.graph.registered:
                native = ui.graph.registered[path][0]
                if sample:
                    stmt = f"if (!UMSF49_SampleLive(k,{v},{native},{sample})) {{ return; }} " + stmt
                if native in {"c_triggerControlTypePulldown", "c_triggerControlTypeListBox"}:
                    stmt = f"UMSF50_ListCapture(k,{v},{native}); " + stmt
            if save and payload == "@caption":
                stmt = f"UMSL48_CheckContent(k,{v},true); " + stmt
            if save and path in ui.rebuild:
                for marker, flag in (("@caption","true"),("@tint","false")):
                    if marker in args[1]:
                        stmt = f"UMSL48_CheckContent(k,{v},{flag}); " + stmt
            recipe = galaxy("CaptureWidget" if save else "RebuildWidget")
            if path in ui.graph.registered_windows:
                # Keep a null global distinct from the explicit invalid handle.
                if save:
                    recipe = "UMSF49_SaveEmptyWindow(k,@field); " + recipe
                else:
                    recipe = recipe.replace("@field=0;", "@field=UMSF49_EmptyWindow(k);")
            if loop_child and slot and slot.replay_parent:
                # The owning projection recreates all cells before this pass.
                # Preserve zero versus invalid even when the outer guard fails.
                create = ""
                recipe = (recipe.replace('UMS_SaveBool(k+"UILive",false);',
                                         'UMS_SaveBool(k+"WasZero49",@field==0); UMS_SaveBool(k+"UILive",false);')
                          .replace("@field=0;", 'if (UMS_LoadBool(k+"WasZero49")) { @field=0; } else { @field=c_invalidDialogControlId; }'))
            if ui.loop_children and t=="Dialog":
                from .layer_rows import guard_window
                recipe = guard_window(ui.loop_children, path, save, recipe)
                if not save:
                    from .layer_rows import borrowed_guard
                    for child, (owner, low, high, _) in ui.loop_children.items():
                        child_slot = ui.widget_slots.get(child)
                        if owner == path and child_slot and child_slot.replay_parent == path:
                            recipe = borrowed_guard(child, low, high) + recipe
            if path in indexed_repairs:
                from .widget_factory import repair_indexed
                recipe = repair_indexed(indexed_repairs[path], owner_slot, recipe, create)
            if path in repairs:
                dirty = repairs[path]
                recipe = galaxy("SiblingRepair49").replace("@dirty",dirty) + recipe
                create += f" {dirty}=UMSL47_Owns(k,true,{v}) && {verified};"
            if not save and path in ui.reset_labels:
                recipe = galaxy("LabelReset") + recipe
                stmt += f" UMSL47_LabelApplied(k,{v});"
            stmt=(recipe
                  .replace("@live",live).replace("@verified",verified)
                  .replace("@field",v).replace("@control",control).replace("@release",release)
                  .replace("@restore",stmt).replace("@capture",stmt).replace("@create",create))
    elif path in ui.isolated:
        stmt=f"UMSL_Widget(k,{v},{ui.isolated[path]},{str(t=='Control').lower()},{str(save).lower()});"
        if slot := ui.widget_slots.get(path):
            if save:
                output.report.append(slot.evidence(path))
            stmt = slot.guard(stmt, v, save)
    elif grid_index:
        stmt = f"if ({v}>0) {{ UMSW_Track(k,{v}); }}"
    elif path in ui.grids:
        stmt=f"if ({v}>0) {{ UMSL_Grid(k,{v},{str(save).lower()}); }}"
        if kind := ui.graph.grid_kinds.get(path):
            from .startup_grids import transfer
            stmt = transfer(output, loops, key_line, v, kind, stmt, save, path in ui.graph.grid_history)
    else:
        raise ValueError(f"No registered widget binding for {path}")
    return stmt


def bind_windows(graph, scripts, rows, scalar, rebuild, observed, lines, signature):
    from ..source import shape

    for path, kind, _ in rows:
        if kind != "Dialog" or path not in observed or path not in scalar and path not in rebuild:
            continue
        effects = scripts.registered_windows.get(shape(path))
        if effects and not (scalar.get(path) or rebuild[path])[0]:
            graph.registered_windows[path] = effects
    for parent, (children, effects) in scripts.relative_hosts.items():
        if (parent in scalar and parent in observed and not scalar[parent][0]
                and all(child in scalar and child in graph.registered_windows for child in children)):
            graph.registered_windows[parent] = effects
            graph.relative_hosts.update(dict.fromkeys(children, parent))
    if graph.relative_hosts:
        lines.append(galaxy("RelativeHost50"))
        signature = (signature, "relative-host50", sorted(graph.relative_hosts.items()))
    if graph.registered_windows:
        signature = (signature, "window-empty49", sorted(graph.registered_windows))
        lines.append(galaxy("RegisteredWindow49"))
    return signature
