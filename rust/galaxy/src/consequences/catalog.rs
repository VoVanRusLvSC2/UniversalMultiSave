//! SDK classification is deliberately explicit. A value-returning function
//! may still allocate a handle, issue an order or consume randomness.
use crate::effects::{LIBRARY_WAITS, NATIVE_WAITS};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub type Property = (&'static str, Option<&'static str>, &'static str);
pub static PROPERTIES: LazyLock<HashMap<&'static str, Property>> = LazyLock::new(|| {
    HashMap::from([
        ("DialogSetPosition", ("Dialog.Position", None, "observed")),
        (
            "DialogSetPositionRelative",
            (
                "Dialog.Relative",
                Some("DialogGetRelativeDialog"),
                "observed",
            ),
        ),
        (
            "DialogSetPositionRelativeToUnit",
            ("Dialog.UnitAttachment", None, "observed"),
        ),
        (
            "DialogSetPositionRelativeToUnitWithAnchor",
            ("Dialog.UnitAttachment", None, "observed"),
        ),
        (
            "DialogControlSetEnabled",
            (
                "Control.Enabled",
                Some("DialogControlIsEnabled"),
                "default-or-observed",
            ),
        ),
        (
            "DialogControlSetVisible",
            (
                "Control.Visible",
                Some("DialogControlIsVisible"),
                "default-or-observed",
            ),
        ),
        ("DialogControlSetSize", ("Control.Size", None, "observed")),
        (
            "DialogControlSetPosition",
            ("Control.Position", None, "observed"),
        ),
        (
            "DialogControlSetPositionRelative",
            ("Control.Relative", None, "observed"),
        ),
        (
            "DialogControlFadeTransparency",
            ("Control.Fade", None, "estimated"),
        ),
        (
            "DialogControlAddItem",
            (
                "Control.Items",
                Some("DialogControlGetItemCount"),
                "observed",
            ),
        ),
        (
            "DialogControlRemoveItem",
            (
                "Control.Items",
                Some("DialogControlGetItemCount"),
                "observed",
            ),
        ),
        (
            "DialogControlRemoveAllItems",
            (
                "Control.Items",
                Some("DialogControlGetItemCount"),
                "observed",
            ),
        ),
        (
            "DialogControlSetPropertyAsString",
            ("Control.String", None, "observed"),
        ),
        (
            "DialogControlSetPropertyAsText",
            ("Control.Text", None, "observed"),
        ),
        (
            "DialogControlSetPropertyAsBool",
            ("Control.Bool", None, "observed"),
        ),
        (
            "TechTreeAbilityAllow",
            (
                "Ability.Allowed",
                Some("TechTreeAbilityIsAllowed"),
                "baseline",
            ),
        ),
        (
            "TechTreeUnitAllow",
            ("Unit.Allowed", Some("TechTreeUnitIsAllowed"), "baseline"),
        ),
        (
            "TechTreeUpgradeAllow",
            (
                "Upgrade.Allowed",
                Some("TechTreeUpgradeIsAllowed"),
                "baseline",
            ),
        ),
        (
            "TechTreeBehaviorAllow",
            (
                "Behavior.Allowed",
                Some("TechTreeBehaviorIsAllowed"),
                "baseline",
            ),
        ),
        (
            "TechTreeSpecificRequirementEnable",
            (
                "Requirement.Enabled",
                Some("TechTreeSpecificRequirementEnabled"),
                "baseline",
            ),
        ),
        (
            "TechTreeSetProduceCap",
            ("Production.Cap", Some("TechTreeGetProduceCap"), "baseline"),
        ),
        (
            "TechTreeRequirementsEnable",
            (
                "Player.Requirements",
                Some("TechTreeRequirementsEnabled"),
                "baseline",
            ),
        ),
        (
            "TechTreeRestrictionsEnable",
            (
                "Player.Restrictions",
                Some("TechTreeRestrictionsEnabled"),
                "baseline",
            ),
        ),
        (
            "TechTreeUpgradeAddLevel",
            ("Upgrade.Level", Some("TechTreeUpgradeCount"), "player"),
        ),
        (
            "PlayerModifyPropertyInt",
            ("Player.Property", None, "player"),
        ),
        (
            "PlayerModifyPropertyFixed",
            ("Player.Property", None, "player"),
        ),
        (
            "TriggerEnable",
            ("Trigger.Enabled", Some("TriggerIsEnabled"), "registered"),
        ),
        (
            "CatalogLinkReplace",
            ("Catalog.Link", Some("CatalogLinkReplacement"), "baseline"),
        ),
        (
            "CatalogFieldValueSet",
            ("Catalog.Field", Some("CatalogFieldValueGet"), "baseline"),
        ),
        (
            "CatalogFieldValueModify",
            ("Catalog.Field", Some("CatalogFieldValueGet"), "baseline"),
        ),
        (
            "CatalogReferenceSet",
            ("Catalog.Reference", Some("CatalogReferenceGet"), "baseline"),
        ),
        (
            "CatalogReferenceModify",
            ("Catalog.Reference", Some("CatalogReferenceGet"), "baseline"),
        ),
        (
            "libNtve_gf_CatalogFieldValueSetAsReal",
            ("Catalog.Field", Some("CatalogFieldValueGet"), "baseline"),
        ),
        (
            "libNtve_gf_CatalogFieldValueModifyBasedOnDefaultValue",
            ("Catalog.Field", Some("CatalogFieldValueGet"), "baseline"),
        ),
        (
            "libNtve_gf_CatalogReferenceSetAsReal",
            ("Catalog.Reference", Some("CatalogReferenceGet"), "baseline"),
        ),
        (
            "libNtve_gf_CatalogReferenceModifyBasedOnDefaultValue",
            ("Catalog.Reference", Some("CatalogReferenceGet"), "baseline"),
        ),
        ("TimerStart", ("Timer.Duration", None, "registered")),
        ("TimerPause", ("Timer.Paused", None, "registered")),
        ("UnitSetScale", ("Unit.Scale", None, "observed")),
        ("UnitSetHeight", ("Unit.Height", None, "estimated")),
        ("VisFillArea", ("Visibility.Area", None, "estimated")),
        ("VisExploreArea", ("Visibility.Area", None, "estimated")),
    ])
});
static WAITS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    NATIVE_WAITS
        .split_whitespace()
        .chain(LIBRARY_WAITS.split_whitespace())
        .collect()
});

pub fn classify(name: &str) -> &'static str {
    if WAITS.contains(name) {
        return "MayWait";
    }
    if name.starts_with("TriggerAddEvent") {
        return "Registration";
    }
    match name {
        "BoardCreate"
        | "CutsceneCreate"
        | "DialogControlCreate"
        | "DialogControlCreateFromTemplate"
        | "DialogControlCreateInPanel"
        | "DialogControlCreateInPanelFromTemplate"
        | "DialogCreate"
        | "ObjectiveCreate"
        | "PingCreate"
        | "PingCreateFromData"
        | "PlayerGroupAll"
        | "PlayerGroupAlliance"
        | "PlayerGroupSingle"
        | "RegionCircle"
        | "TimerCreate"
        | "TimerWindowCreate"
        | "TriggerCreate"
        | "UnitCargoCreate"
        | "UnitCreate"
        | "UnitCreateEffectUnit"
        | "UnitGroup"
        | "UnitGroupEmpty"
        | "VisRevealerCreate"
        | "libNtve_gf_CreateDialogItemButton"
        | "libNtve_gf_CreateDialogItemCheckBox"
        | "libNtve_gf_CreateDialogItemImage"
        | "libNtve_gf_CreateDialogItemLabel"
        | "libNtve_gf_CreatePingFacingAngle"
        | "libNtve_gf_CreateUnitsWithDefaultFacing" => "Create",
        "BoardDestroy"
        | "DialogControlDestroy"
        | "DialogControlDestroyAll"
        | "DialogDestroy"
        | "DialogDestroyAll"
        | "ObjectiveDestroy"
        | "PingDestroy"
        | "PingDestroyAll"
        | "TimerWindowDestroy"
        | "TriggerDestroy"
        | "UnitKill"
        | "UnitRemove"
        | "VisRevealerDestroy" => "Destroy",
        "GameOver" | "TriggerExecute" | "TriggerSendEvent" | "TriggerStop" => "Dispatch",
        "AIAttackWaveAddUnits4"
        | "AIAttackWaveSend"
        | "AIAttackWaveSetGatherPoint"
        | "AIAttackWaveSetTargetPlayer"
        | "AICampaignStart"
        | "AISetAPM"
        | "AITimePause"
        | "AIToggleBulliesInRegion"
        | "BehaviorAddToSharedTrackedUnitList"
        | "CameraSetBounds"
        | "DialogControlSetPropertyAsColor"
        | "DialogControlSetPropertyAsFixed"
        | "DialogControlSetPropertyAsInt"
        | "DialogSetImageVisible"
        | "DialogSetVisible"
        | "ObjectiveSetName"
        | "ObjectiveSetState"
        | "PingSetPosition"
        | "PlayerSetAlliance"
        | "PlayerSetSkin"
        | "TextExpressionAssemble"
        | "TextExpressionSetToken"
        | "UISetCursorVisible"
        | "UISetMode"
        | "UnitAbilityAdd"
        | "UnitAbilityChangeCardId"
        | "UnitAbilityChangeLink"
        | "UnitAbilityRemove"
        | "UnitBehaviorAddPlayer"
        | "UnitBehaviorRemovePlayer"
        | "UnitGroupAdd"
        | "UnitGroupAddUnitGroup"
        | "UnitGroupRemoveUnitGroup"
        | "UnitInventoryAdd"
        | "UnitLootDropPoint"
        | "UnitLootDropUnit"
        | "UnitSetOwner"
        | "UnitSetPosition"
        | "UnitSetPropertyFixed"
        | "UnitSetPropertyInt"
        | "libNtve_gf_RescueUnit"
        | "libNtve_gf_SetAlliance"
        | "libNtve_gf_SetDialogItemText" => "Mutation",
        "UnitGroupIssueOrder"
        | "UnitIssueOrder"
        | "libLbty_gf_OrderWorkerstoGatherNearbyResources" => "Order",
        "RandomFixed" | "RandomInt" | "UnitGroupRandomUnit" => "Random",
        "CameraInfoFromId"
        | "CatalogFieldValueGet"
        | "CatalogLinkReplacement"
        | "CatalogReferenceGet"
        | "DialogControlGetItemCount"
        | "DialogControlGetSelectedItem"
        | "DialogControlGetType"
        | "DialogControlIsEnabled"
        | "DialogControlIsVisible"
        | "DialogControlLastCreated"
        | "DialogGetRelativeDialog"
        | "DialogLastCreated"
        | "EventDialogControl"
        | "EventKeyPressed"
        | "EventPlayer"
        | "EventTimer"
        | "EventUnit"
        | "GameAttributeGameValue"
        | "ObjectiveLastCreated"
        | "PingLastCreated"
        | "PlayerGetAlliance"
        | "PlayerGetPropertyFixed"
        | "PlayerGetPropertyInt"
        | "PlayerHandle"
        | "PlayerStatus"
        | "PointFromId"
        | "RegionContainsPoint"
        | "RegionEntireMap"
        | "RegionFromId"
        | "RegionGetAttachUnit"
        | "RegionGetCenter"
        | "TechTreeAbilityIsAllowed"
        | "TechTreeBehaviorIsAllowed"
        | "TechTreeGetProduceCap"
        | "TechTreeRequirementsEnabled"
        | "TechTreeRestrictionsEnabled"
        | "TechTreeSpecificRequirementEnabled"
        | "TechTreeUnitCount"
        | "TechTreeUnitIsAllowed"
        | "TechTreeUpgradeCount"
        | "TechTreeUpgradeIsAllowed"
        | "TimerGetDuration"
        | "TimerGetElapsed"
        | "TimerGetRemaining"
        | "TimerIsPaused"
        | "TimerLastStarted"
        | "TriggerActiveCount"
        | "TriggerGetCurrent"
        | "TriggerGetEvalCount"
        | "TriggerGetExecCount"
        | "TriggerGetFunction"
        | "TriggerIsEnabled"
        | "UnitAbilityExists"
        | "UnitBehaviorCount"
        | "UnitFromId"
        | "UnitGetFacing"
        | "UnitGetHeight"
        | "UnitGetOwner"
        | "UnitGetPosition"
        | "UnitGetPropertyFixed"
        | "UnitGetPropertyInt"
        | "UnitGetTag"
        | "UnitGetType"
        | "UnitGroupClosestToPoint"
        | "UnitGroupCount"
        | "UnitGroupHasUnit"
        | "UnitGroupUnitFromEnd"
        | "UnitIsAlive"
        | "UnitLastCreated"
        | "UnitLastCreatedGroup"
        | "UnitOrderCount"
        | "VisRevealerLastCreated"
        | "libNtve_gf_CinematicPortrait" => "Read",
        "AbilityCommand"
        | "ColorWithAlpha"
        | "IntToText"
        | "Order"
        | "OrderTargetingPoint"
        | "OrderTargetingUnit"
        | "SoundLink"
        | "StringExternal"
        | "StringToText"
        | "TransmissionSourceFromModel"
        | "UnitFilter"
        | "UnitRefFromUnit"
        | "UnitRefFromVariable" => "Value",
        "CameraApplyInfo"
        | "SoundPlayAtPoint"
        | "SoundPlayForPlayer"
        | "UIDisplayMessage"
        | "libNtve_gf_CinematicMode"
        | "libNtve_gf_SendTransmissionSimple" => "VisualTransition",
        "DialogControlFadeTransparency" => "VisualTransition",
        _ if PROPERTIES.contains_key(name) => "Mutation",
        _ => "Unclassified",
    }
}

pub fn evidence(name: &str, effect: &str, parsed: bool, resolved: bool) -> Value {
    let spec = PROPERTIES
        .get(name)
        .filter(|_| effect != "Local" && resolved);
    json!({"parsed":parsed,"resolved":resolved,"classified":!matches!(effect,"Unclassified"|"Local"),
        "captured":null,"restored":null,"verified":null,"tested":null,
        "estimated":spec.is_some_and(|x|x.2=="estimated"),
        "unsupported":(!resolved).then_some(true),
        "strategy":spec.map(|x|x.2),"readback":spec.and_then(|x|x.1)})
}
