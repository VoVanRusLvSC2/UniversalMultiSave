//! One declaration of the generic transfers used by the emitter and audit.
//! Conditional types require object-specific proof before using a codec.
pub const TYPES: &[(&str, &str)] = &[
    ("int", "Int"),
    ("fixed", "Real"),
    ("datetime", "Int"),
    ("string", "String"),
    ("bool", "Bool"),
    ("unit", "Unit"),
    ("unitgroup", "Group"),
    ("point", "Point"),
    ("soundlink", "SoundLink"),
    ("unitfilter", "Filter"),
    ("camerainfo", "CameraInfo"),
    ("byte", "Byte"),
    ("color", "Color"),
    ("text", "Text"),
    ("unitref", "Reference"),
    ("abilcmd", "Command"),
    ("order", "Order"),
];
pub const LIVE: &[(&str, &str)] = &[
    ("marker", "MarkerState"),
    ("TimerWindow", "WindowState"),
    ("region", "RegionState"),
    ("Ping", "PingState"),
];
pub const PARTIAL:&[(&str,&str)]=&[
    ("marker","Existing marker caster and flags"),
    ("timer","Pause state only. Use RegisterTimerEx for a known period."),
    ("TimerWindow","Visibility on an existing window"),
    ("region","Placed region identity, offset and host. Dynamic identities are session-local. Shape edits are not rewound."),
    ("Ping","Readable properties on a live ping"),
    ("unitref","Resolved target only"),
    ("order","Command, player and directly readable targets"),
    ("Objective","Existing objective state"),
    ("Dialog","Existing window"),
    ("Control","Existing control"),
    ("trigger","Live registered trigger. Enabled state and logical run/evaluation counts. No reconstruction of destroyed handlers."),
    ("revealer","Keep current handle. Galaxy has no enabled-state getter."),
];
pub const UI: &[&str] = &["Dialog", "Control"];

pub fn policy(name: &str) -> &'static str {
    if PARTIAL.iter().chain(LIVE).any(|(key, _)| *key == name) {
        "Conditional"
    } else if TYPES.iter().any(|(key, _)| *key == name) || matches!(name, "playergroup" | "bitmask")
    {
        "ValueCodec"
    } else if matches!(
        name,
        "bank" | "generichandle" | "funcref" | "arrayref" | "structref"
    ) {
        "ExternalOrReference"
    } else {
        "NoGenericCodec"
    }
}
