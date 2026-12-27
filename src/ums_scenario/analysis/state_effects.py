"""State dependencies over Recovery nodes. Keep evidence separate from coverage."""
from collections import defaultdict, deque

# Effects for which we know what the engine changes. A getter is not test evidence.
# Property, readback after replay (where implemented), strategy.
PROPERTIES = {
    "DialogSetPosition": ("Dialog.Position", None, "observed"),
    "DialogSetPositionRelative": ("Dialog.Relative", "DialogGetRelativeDialog", "observed"),
    "DialogSetPositionRelativeToUnit": ("Dialog.UnitAttachment", None, "observed"),
    "DialogSetPositionRelativeToUnitWithAnchor": ("Dialog.UnitAttachment", None, "observed"),
    "DialogControlSetEnabled": ("Control.Enabled", "DialogControlIsEnabled", "default-or-observed"),
    "DialogControlSetVisible": ("Control.Visible", "DialogControlIsVisible", "default-or-observed"),
    "DialogControlSetSize": ("Control.Size", None, "observed"),
    "DialogControlSetPosition": ("Control.Position", None, "observed"),
    "DialogControlSetPositionRelative": ("Control.Relative", None, "observed"),
    "DialogControlFadeTransparency": ("Control.Fade", None, "estimated"),
    "DialogControlAddItem": ("Control.Items", "DialogControlGetItemCount", "observed"),
    "DialogControlRemoveItem": ("Control.Items", "DialogControlGetItemCount", "observed"),
    "DialogControlRemoveAllItems": ("Control.Items", "DialogControlGetItemCount", "observed"),
    "DialogControlSetPropertyAsString": ("Control.String", None, "observed"),
    "DialogControlSetPropertyAsText": ("Control.Text", None, "observed"),
    "DialogControlSetPropertyAsBool": ("Control.Bool", None, "observed"),
    "TechTreeAbilityAllow": ("Ability.Allowed", "TechTreeAbilityIsAllowed", "baseline"),
    "TechTreeUnitAllow": ("Unit.Allowed", "TechTreeUnitIsAllowed", "baseline"),
    "TechTreeUpgradeAllow": ("Upgrade.Allowed", "TechTreeUpgradeIsAllowed", "baseline"),
    "TechTreeBehaviorAllow": ("Behavior.Allowed", "TechTreeBehaviorIsAllowed", "baseline"),
    "TechTreeSpecificRequirementEnable": ("Requirement.Enabled", "TechTreeSpecificRequirementEnabled", "baseline"),
    "TechTreeSetProduceCap": ("Production.Cap", "TechTreeGetProduceCap", "baseline"),
    "TechTreeRequirementsEnable": ("Player.Requirements", "TechTreeRequirementsEnabled", "baseline"),
    "TechTreeRestrictionsEnable": ("Player.Restrictions", "TechTreeRestrictionsEnabled", "baseline"),
    "TechTreeUpgradeAddLevel": ("Upgrade.Level", "TechTreeUpgradeCount", "player"),
    "PlayerModifyPropertyInt": ("Player.Property", None, "player"),
    "PlayerModifyPropertyFixed": ("Player.Property", None, "player"),
    "TriggerEnable": ("Trigger.Enabled", "TriggerIsEnabled", "registered"),
    "CatalogLinkReplace": ("Catalog.Link", "CatalogLinkReplacement", "baseline"),
    "CatalogFieldValueSet": ("Catalog.Field", "CatalogFieldValueGet", "baseline"),
    "CatalogFieldValueModify": ("Catalog.Field", "CatalogFieldValueGet", "baseline"),
    "CatalogReferenceSet": ("Catalog.Reference", "CatalogReferenceGet", "baseline"),
    "CatalogReferenceModify": ("Catalog.Reference", "CatalogReferenceGet", "baseline"),
    "libNtve_gf_CatalogFieldValueSetAsReal": ("Catalog.Field", "CatalogFieldValueGet", "baseline"),
    "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue": ("Catalog.Field", "CatalogFieldValueGet", "baseline"),
    "libNtve_gf_CatalogReferenceSetAsReal": ("Catalog.Reference", "CatalogReferenceGet", "baseline"),
    "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue": ("Catalog.Reference", "CatalogReferenceGet", "baseline"),
    "TimerStart": ("Timer.Duration", None, "registered"),
    "TimerPause": ("Timer.Paused", None, "registered"),
    "UnitSetScale": ("Unit.Scale", None, "observed"),
    "UnitSetHeight": ("Unit.Height", None, "estimated"),
    "VisFillArea": ("Visibility.Area", None, "estimated"),
    "VisExploreArea": ("Visibility.Area", None, "estimated"),
}
READS = {getter for _, getter, _ in PROPERTIES.values() if getter} | {
    "PlayerGetPropertyInt", "PlayerGetPropertyFixed", "EventUnit", "EventPlayer",
    "EventDialogControl", "EventTimer", "TriggerGetExecCount", "TriggerGetEvalCount",
}
# Keep classifications explicit. A value-returning function can issue an
# order, consume the random stream, or allocate a handle.
CATEGORIES = {
    "Read": """CameraInfoFromId DialogControlLastCreated DialogLastCreated EventKeyPressed
        GameAttributeGameValue ObjectiveLastCreated PingLastCreated PlayerHandle PlayerStatus
        PointFromId RegionEntireMap RegionFromId RegionGetAttachUnit TechTreeUnitCount
        TriggerGetCurrent UnitFromId UnitGetOwner UnitGetPropertyFixed UnitGroupClosestToPoint
        UnitGroupCount UnitGroupHasUnit UnitGroupUnitFromEnd UnitIsAlive UnitLastCreated
        UnitLastCreatedGroup VisRevealerLastCreated libNtve_gf_CinematicPortrait
        UnitGetFacing UnitGetHeight UnitGetType UnitGetTag UnitGetPosition UnitGetPropertyInt
        PlayerGetAlliance UnitAbilityExists UnitBehaviorCount UnitOrderCount
        DialogControlGetType DialogControlGetItemCount DialogControlGetSelectedItem
        TriggerActiveCount TriggerGetFunction TriggerIsEnabled TimerGetRemaining""",
    "Value": """AbilityCommand ColorWithAlpha IntToText Order OrderTargetingPoint
        OrderTargetingUnit SoundLink StringExternal StringToText TransmissionSourceFromModel
        UnitFilter UnitRefFromUnit UnitRefFromVariable""",
    "Random": "RandomInt RandomFixed UnitGroupRandomUnit",
    "Create": """ObjectiveCreate PlayerGroupAll PlayerGroupSingle PlayerGroupAlliance
        RegionCircle UnitCargoCreate UnitGroup UnitGroupEmpty VisRevealerCreate
        libNtve_gf_CreateDialogItemButton libNtve_gf_CreateDialogItemLabel
        libNtve_gf_CreateDialogItemCheckBox libNtve_gf_CreateDialogItemImage
        libNtve_gf_CreatePingFacingAngle libNtve_gf_CreateUnitsWithDefaultFacing
        DialogControlCreate DialogControlCreateFromTemplate DialogControlCreateInPanel
        DialogControlCreateInPanelFromTemplate PingCreate PingCreateFromData
        TriggerCreate UnitCreate UnitCreateEffectUnit CutsceneCreate""",
    "Destroy": """PingDestroy PingDestroyAll UnitKill VisRevealerDestroy TriggerDestroy
        DialogControlDestroy DialogControlDestroyAll DialogDestroyAll ObjectiveDestroy BoardDestroy""",
    "Mutation": """AIAttackWaveAddUnits4 AIAttackWaveSend AIAttackWaveSetGatherPoint
        AIAttackWaveSetTargetPlayer AICampaignStart AISetAPM AITimePause AIToggleBulliesInRegion
        CameraSetBounds DialogSetImageVisible DialogSetVisible ObjectiveSetName ObjectiveSetState
        PingSetPosition TextExpressionAssemble TextExpressionSetToken UISetCursorVisible
        UnitBehaviorAddPlayer UnitBehaviorRemovePlayer UnitGroupAdd UnitGroupAddUnitGroup
        UnitGroupRemoveUnitGroup libNtve_gf_RescueUnit libNtve_gf_SetAlliance
        libNtve_gf_SetDialogItemText UnitAbilityAdd UnitAbilityRemove UnitInventoryAdd
        UnitAbilityChangeCardId UnitAbilityChangeLink UnitLootDropPoint UnitLootDropUnit
        BehaviorAddToSharedTrackedUnitList UnitSetOwner UnitSetPosition UnitSetPropertyFixed
        UnitSetPropertyInt PlayerSetAlliance CatalogFieldValueSet CatalogFieldValueModify
        CatalogReferenceSet CatalogReferenceModify CatalogLinkReplace
        libNtve_gf_CatalogFieldValueSetAsReal libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue
        libNtve_gf_CatalogReferenceSetAsReal libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue
        DialogControlSetPropertyAsFixed
        DialogControlSetPropertyAsColor DialogControlSetPropertyAsInt""",
    "Order": """UnitGroupIssueOrder UnitIssueOrder libLbty_gf_OrderWorkerstoGatherNearbyResources""",
    "VisualTransition": """CameraApplyInfo SoundPlayAtPoint SoundPlayForPlayer UIDisplayMessage
        libNtve_gf_CinematicMode libNtve_gf_SendTransmissionSimple""",
    "Dispatch": "TriggerSendEvent TriggerExecute TriggerStop GameOver",
}
EFFECTS = {name: kind for kind, members in CATEGORIES.items() for name in members.split()}

ASSIGN = {"EqualsToken", "PlusEqualsToken", "MinusEqualsToken", "AsteriskEqualsToken",
          "SlashEqualsToken", "PercentEqualsToken", "AmpersandEqualsToken", "BarEqualsToken",
          "CaretEqualsToken", "LessThanLessThanEqualsToken", "GreaterThanGreaterThanEqualsToken"}


def evidence(name, effect, parsed, resolved):
    """None means unproven, never infer a verified round trip from a wrapper."""
    spec = PROPERTIES.get(name) if effect != "Local" and resolved else None
    return dict(parsed=parsed, resolved=resolved, classified=effect not in ("Unclassified", "Local"),
                captured=None, restored=None, verified=None, tested=None,
                estimated=bool(spec and spec[2] == "estimated"),
                unsupported=True if not resolved else None,
                strategy=spec[2] if spec else None, readback=spec[1] if spec else None)


def dependency_graph(project, trees, catalog):
    """Use node ranges for argument and field identity, then close over recursive calls."""
    names = defaultdict(set)
    by_arity = defaultdict(set)
    records, edges, reverse = {}, defaultdict(set), defaultdict(set)
    unresolved = []
    effects = defaultdict(set)
    for path, tree in trees.items():
        for i, (start, _, name) in enumerate(tree["functions"]):
            key = f"{path}#{start}"
            names[name].add(key)
            records[key] = dict(file=path, name=name, start=start, actions=[], reads=[], writes=[])
        arities = defaultdict(int)
        for _, _, _, kind, owner, _ in tree["nodes"]:
            if kind == "ParameterDeclaration":
                arities[owner] += 1
        for i, (start, _, _) in enumerate(tree["functions"]):
            by_arity[arities[i]].add(f"{path}#{start}")

    # TriggerExecute dispatches through a handle. Keep asynchronous effects
    # separate from blocking calls so a child's Wait cannot suspend its parent.
    callbacks = defaultdict(set)
    creation_counts = defaultdict(int)
    deferred = defaultdict(set)
    synchronous = defaultdict(set)
    if "TriggerCreate" not in names:
        for tree in trees.values():
            for binding in tree["triggers"]:
                if binding["name"] == "TriggerCreate" and binding["handle"]:
                    handle = binding["handle"]
                    creation_counts[handle] += 1
                    callbacks[handle].update(names.get(binding["callback"], ()))

    for path, tree in trees.items():
        nodes = tree["nodes"]
        source = project[path]
        keys = [f"{path}#{a}" for a, _, _ in tree["functions"]]
        types = dict(tree.get("semantic", {}).get("types", []))
        children = defaultdict(list)
        for i, node in enumerate(nodes):
            children[node[2]].append(i)

        def spell(index):
            a, b = nodes[index][:2]
            return source[a:b].strip()

        for i, (a, b, parent, kind, owner, line) in enumerate(nodes):
            if owner < 0:
                continue
            key = keys[owner]
            row = records[key]
            parts = children[i]
            if kind == "BinaryExpression" and len(parts) == 3 and nodes[parts[1]][3] in ASSIGN:
                field = spell(parts[0])
                row["writes"].append(dict(line=line, field=field, type=types.get(parts[0])))
                effects[key].add("variable " + field)
                if nodes[parts[1]][3] != "EqualsToken":
                    row["reads"].append(field)
            if kind in {"Identifier", "ElementAccessExpression", "PropertyAccessExpression"}:
                siblings = children[parent]
                pk = nodes[parent][3]
                if (pk in {"VariableDeclaration", "FunctionDeclaration", "ParameterDeclaration"} and kind=="Identifier"
                        and not any(nodes[j][3]=="EqualsToken" and j<i for j in siblings)):
                    continue
                if pk == "CallExpression" and siblings[0] == i:
                    continue
                if pk == "BinaryExpression" and siblings[0] == i and len(siblings)==3 and nodes[siblings[1]][3]=="EqualsToken":
                    continue
                row["reads"].append(spell(i))
            if kind != "CallExpression" or not parts:
                continue
            name = spell(parts[0])
            args = [spell(j) for j in parts[1:]]
            indirect = "funcref" in types.get(parts[0], "")
            targets = set(by_arity[len(args)] if indirect else names.get(name, ()))
            entry = catalog.get(name, {})
            effect = "Local" if targets else entry.get("effect", "Unclassified")
            # A local declaration shadows the SDK name. Its body supplies
            # effects through the call graph, never through a native recipe.
            spec = PROPERTIES.get(name) if entry and not targets and not indirect else None
            action = dict(start=a, end=b, line=line, name=name, arguments=args, effect=effect)
            action["evidence"] = evidence(name, effect, True, bool(entry or targets) and not indirect)
            if spec:
                field = spec[0]
                if name.startswith("PlayerModifyProperty") and len(args)>1:
                    field = "Player." + args[1]
                action["property"] = field
                effects[key].add(field)
            elif effect != "Local":
                effects[key].add(effect + " " + name)
            if targets:
                edges[key].update(targets)
                synchronous[key].update(targets)
                for target in targets:
                    reverse[target].add(key)
            if indirect or len(targets)>1 or not (entry or targets):
                reason = "indirect (arity superset)" if indirect else "overlap" if targets else "unknown target"
                action.update(uncertainty=reason, candidates=sorted(targets))
                if indirect:
                    action["evidence"]["unsupported"] = None
                unresolved.append(dict(owner=key, line=line, name=name, reason=reason))
            if name in {"TriggerExecute", "TriggerEvaluate"} and args and not targets and not indirect:
                handle = args[0]
                candidates = callbacks.get(handle, set())
                wait = name == "TriggerEvaluate" or len(args) < 3 or args[2] != "false"
                action["dispatch"] = dict(handle=handle, candidates=sorted(candidates),
                                          canBlock=wait, binding="candidate")
                # A handle can be reassigned or shadowed. Never infer that a
                # literal creation site proves a unique runtime target.
                action["dispatch"]["creationSites"] = creation_counts.get(handle, 0)
                unresolved.append(dict(owner=key, line=line, name=name,
                                       reason="trigger handle candidates" if candidates else "dynamic trigger handle"))
                for target in candidates:
                    edges[key].add(target)
                    reverse[target].add(key)
                    (synchronous if wait else deferred)[key].add(target)
            row["actions"].append(action)

    # An indirect call inside a helper affects its trigger too, including cycles.
    # A synchronous edge takes precedence when the same callback is
    # also launched in the background. Include ordinary function calls.
    for owner, background in deferred.items():
        background.difference_update(synchronous[owner])
    ambiguous = {item["owner"] for item in unresolved}
    pending = deque(records)
    scheduled = set(records)
    while pending:
        callee = pending.popleft()
        scheduled.remove(callee)
        for caller in reverse[callee]:
            old_size = len(effects[caller])
            if callee in deferred.get(caller, ()):
                effects[caller].update("Async " + effect if effect.startswith("MayWait ") else effect
                                       for effect in tuple(effects[callee]))
            else:
                effects[caller].update(effects[callee])
            changed = len(effects[caller]) > old_size
            if callee in ambiguous and caller not in ambiguous:
                ambiguous.add(caller)
                changed = True
            if changed and caller not in scheduled:
                pending.append(caller)
                scheduled.add(caller)
    for key, row in records.items():
        row["reads"] = sorted(set(row["reads"]))
        row["calls"] = sorted(edges[key])
        row["uncertain"] = key in ambiguous
        row["consequences"] = sorted(effects[key])
        row["mayWait"] = any(item.startswith("MayWait ") for item in effects[key])
    triggers = []
    # A library can register events for a trigger created in another file.
    # Spellings are candidate keys. Flag repeated or cross-file handles so
    # consumers never treat coincidentally equal local names as proven aliases.
    events = defaultdict(list)
    creations = defaultdict(int)
    for path, tree in trees.items():
        for binding in tree["triggers"]:
            if binding["name"] == "TriggerCreate":
                creations[binding["handle"]] += 1
            elif binding["handle"]:
                events[binding["handle"]].append(dict(binding, file=path))
    for path, tree in trees.items():
        for binding in tree["triggers"]:
            if binding["name"] != "TriggerCreate":
                continue
            handlers = sorted(names.get(binding["callback"], ()))
            handle = binding["handle"]
            candidates = events.get(handle, [])
            uncertain = (not handle or creations[handle] != 1 or len(handlers) != 1
                         or any(h in ambiguous for h in handlers)
                         or any(event["file"] != path for event in candidates))
            triggers.append(dict(file=path, line=binding["line"], handle=binding["handle"],
                                 callback=binding["callback"], handlers=handlers,
                                 events=candidates, uncertain=uncertain,
                                 consequences=sorted(set().union(*(effects[h] for h in handlers)))))
    return dict(functions=records, triggers=triggers, uncertain=unresolved,
                parseErrors={k:t["errors"] for k,t in trees.items() if t["errors"]})
