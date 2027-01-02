//! Capability rules shared by UI analysis and packed-output verification.
//! An operation is covered by construction, journalling or a typed read.
//! No fallback to generic string getters on template controls.
use super::Names;
use std::sync::LazyLock;
const ITEM: &str = "libNtve_gf_SetDialogItem";
const IMAGE: &str = "libNtve_gf_CreateDialogItemImage";
const BUTTON: &str = "libNtve_gf_CreateDialogItemButton";

fn group(prefix: &str, suffixes: &[&str]) -> Names {
    suffixes
        .iter()
        .map(|suffix| format!("{prefix}{suffix}"))
        .collect()
}
fn item(suffixes: &[&str]) -> Names {
    group(ITEM, suffixes)
}
fn control(suffixes: &[&str]) -> Names {
    group("DialogControl", suffixes)
}

// UMSX_StockPosition47 samples absolute geometry for each active player.
// CheckStock47 reads it and the enabled flag after deferred placement.
pub(crate) fn projected_reads(kind: &str, maker: &str, ops: &Names) -> Names {
    let mut reads = Names::new();
    if !matches!((kind, maker), ("Image", IMAGE) | ("Button", BUTTON)) {
        return reads;
    }
    if kind == "Button" {
        reads.insert("DialogControlIsEnabled".into());
    }
    if !ops.contains("DialogControlSetFullDialog")
        && !ops.contains("DialogControlSetPositionRelative")
    {
        reads.extend(control(&[
            "GetWidth",
            "GetHeight",
            "GetOffsetX",
            "GetOffsetY",
        ]));
    }
    reads
}

static LAYOUT: LazyLock<Names> = LazyLock::new(|| {
    control(&[
        "SetSize",
        "SetPosition",
        "SetVisible",
        "SetEnabled",
        "IsVisible",
        "Destroy",
        "FadeTransparency",
    ])
});
static JOURNAL: LazyLock<Names> = LazyLock::new(|| {
    item(&[
        "Image",
        "Image2",
        "ImageType2",
        "Text",
        "Tooltip",
        "Color",
        "Desaturated",
    ])
});
static OVERRIDES: LazyLock<Names> = LazyLock::new(|| {
    item(&[
        "ImageType",
        "Style",
        "RenderPriority",
        "DesaturationColor",
        "AcceptMouse",
        "Image2",
        "BackgroundVisible",
    ])
});

pub fn covered(kind: &str, makers: &[String], baseline: &Names) -> Names {
    let mut ops = LAYOUT.clone();
    match kind {
        "ProgressBar" => {
            // The numeric range has getters. Fill requires an explicit seed.
            ops.extend(RANGE.iter().cloned());
            let fill = format!("{ITEM}FillColor");
            if baseline.contains(&fill) {
                ops.insert(fill);
            }
            return ops;
        }
        "CheckBox" => {
            ops.extend(item(&["Checked", "Tooltip"]));
            return ops;
        }
        _ => {}
    }
    ops.extend(JOURNAL.iter().cloned());
    ops.insert("DialogControlSetFullDialog".into());
    if kind == "Image" {
        ops.remove("libNtve_gf_SetDialogItemText");
        let rotation = format!("{ITEM}Rotation");
        if baseline.contains(&rotation) {
            ops.insert(rotation);
        }
    }
    if kind == "Label" {
        if !baseline.contains("libNtve_gf_SetDialogItemColor") {
            ops.remove("libNtve_gf_SetDialogItemColor");
        }
        ops.remove("libNtve_gf_SetDialogItemImage");
    }
    if kind != "Button" {
        ops.remove("libNtve_gf_SetDialogItemImage2");
    }
    ops.extend(OVERRIDES.intersection(baseline).cloned());
    if makers == [IMAGE] {
        ops.extend(item(&["ImageType", "BlendMode"]));
    }
    ops
}

static LIST_REQUIRED: LazyLock<Names> =
    LazyLock::new(|| control(&["SetSize", "SetPosition", "AddItem"]));
static LIST_ALLOWED: LazyLock<Names> = LazyLock::new(|| {
    &*LIST_REQUIRED
        | &control(&[
            "SelectItem",
            "SetVisible",
            "GetSelectedItem",
            "FadeTransparency",
        ])
});
pub fn literal_edit_owner(child: &str, parent: &str) -> bool {
    let Some((base, slot)) = parent.strip_suffix(']').and_then(|s| s.rsplit_once('[')) else {
        return false;
    };
    !base.is_empty()
        && !base.contains('[')
        && !child.contains('[')
        && slot
            .parse::<usize>()
            .is_ok_and(|value| value.to_string() == slot)
}

pub fn direct_edit_contract(writes: &Names) -> bool {
    writes.len() == 3
        && [
            "DialogControlSetSize",
            "DialogControlSetPosition",
            "libNtve_gf_SetDialogItemEditorValue",
        ]
        .iter()
        .all(|op| writes.contains(*op))
}

pub fn list_contract(writes: &Names, dynamic: bool) -> bool {
    LIST_REQUIRED.is_subset(writes)
        && writes
            .iter()
            .all(|op| LIST_ALLOWED.contains(op) || dynamic && op == "DialogControlRemoveAllItems")
}

/// Registered stock widgets have constructor defaults which are not
/// guaranteed by arbitrary XML controls or by a borrowed native ID.
pub fn registered(kind: &str, writes: &Names, baseline: &Names) -> Names {
    let mut ops = match kind {
        "EditBox" => &control(&["SetSize", "SetPosition"]) | &item(&["EditorValue"]),
        "ListBox" | "Pulldown" => &*LIST_ALLOWED | &control(&["FadeTransparency"]),
        _ => covered(
            kind,
            &[format!("libNtve_gf_CreateDialogItem{kind}")],
            baseline,
        ),
    };
    if kind == "Image" {
        ops.extend(item(&["Rotation"]));
    }
    if kind == "Button" {
        ops.extend(control(&["IsEnabled"]));
    }
    if !writes.contains("DialogControlSetFullDialog") {
        ops.extend(control(&[
            "GetWidth",
            "GetHeight",
            "GetOffsetX",
            "GetOffsetY",
        ]));
    }
    ops
}

/// Paired with the window reuse predicate (bits 256 and 8192).
pub(crate) fn window_resets() -> Names {
    item(&["Style", "RenderPriority"])
}

/// The numeric flags are part of the UMS12 property bank layout.
fn bit(kind: &str, op: &str) -> u32 {
    match (kind, op.strip_prefix(ITEM).unwrap_or_default()) {
        ("Label", "Color") => 1,
        ("Image", "DesaturationColor") => 32768,
        ("Image", "TintColor") => 524288,
        ("Button", "ImageType") => 1024,
        ("Button", "AcceptMouse") => 262144,
        ("Button", "AllowedMouseButtons") => 8388608,
        ("Button", "ClickOnDown") => 16384,
        _ => 0,
    }
}

/// Without a coverage set this is the writable upper bound used by the
/// verifier. During capture, even one unsafe getter invalidates the sample.
pub fn samples(kind: &str, makers: &[String], writes: &Names, covered: Option<&Names>) -> u32 {
    let mut mask = 0;
    for op in writes {
        if let Some(known) = covered {
            if known.contains(op) {
                continue;
            }
            if bit(kind, op) == 0
                || (op == "libNtve_gf_SetDialogItemTintColor" && makers != [IMAGE])
                || (op == "libNtve_gf_SetDialogItemImageType" && makers != [BUTTON])
            {
                return 0;
            }
        }
        mask |= bit(kind, op);
    }
    mask
}

pub static RANGE: LazyLock<Names> =
    LazyLock::new(|| item(&["MinimumValue", "MaximumValue", "CurrentValue"]));
pub static SETUP: LazyLock<Names> =
    LazyLock::new(|| &*RANGE | &control(&["SetPosition", "SetSize"]));
pub static ALLOWED: LazyLock<Names> =
    LazyLock::new(|| &*SETUP | &control(&["SetEnabled", "SetVisible"]));

#[derive(Copy, Clone)]
pub enum Meter {
    Seat,
    Projected,
    Retained,
    Fixed,
}

struct Contract {
    required: Names,
    allowed: Names,
    seed: Names,
}

static RETAINED: LazyLock<Contract> = LazyLock::new(|| {
    let tint = item(&["TintColor"]);
    let required = &*SETUP | &tint;
    Contract {
        allowed: &required | &item(&["Tooltip"]),
        required,
        seed: &*RANGE | &tint,
    }
});
static FIXED: LazyLock<Contract> = LazyLock::new(|| {
    let seed = item(&["FillColor", "Image", "Color"]);
    let required = &(&*RANGE | &control(&["SetPositionRelative", "SetSize"])) | &seed;
    Contract {
        allowed: &required | &control(&["SetVisible"]),
        required,
        seed,
    }
});

pub fn meter_art() -> &'static Names {
    &FIXED.seed
}

impl Meter {
    pub fn accepts(
        self,
        makers: &[String],
        writes: &Names,
        events: bool,
        escaped: bool,
        baseline: &Names,
    ) -> bool {
        if makers != ["DialogControlCreate"] || events || escaped {
            return false;
        }
        let contract = match self {
            Self::Seat | Self::Projected => {
                return SETUP.is_subset(writes)
                    && writes.is_subset(&ALLOWED)
                    && (matches!(self, Self::Seat) || RANGE.is_subset(baseline))
            }
            Self::Retained => &*RETAINED,
            Self::Fixed => &*FIXED,
        };
        contract.required.is_subset(writes)
            && writes.is_subset(&contract.allowed)
            && contract.seed.is_subset(baseline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_partial_sample_cannot_authorize_unknown_mutations() {
        let stock = [BUTTON.to_owned()];
        let writes = item(&["ImageType", "AcceptMouse"]);
        let empty = Names::new();
        assert_eq!(
            samples("Button", &stock, &writes, Some(&empty)),
            1024 | 262144
        );
        assert_eq!(samples("Button", &[], &writes, Some(&empty)), 0);
        let opaque = &writes | &item(&["Unknown"]);
        assert_eq!(samples("Button", &stock, &opaque, Some(&empty)), 0);
        assert_eq!(samples("Button", &stock, &opaque, None), 1024 | 262144);
    }
    #[test]
    fn progress_contracts_are_not_interchangeable() {
        let makers = ["DialogControlCreate".into()];
        let empty = Names::new();
        assert!(Meter::Seat.accepts(&makers, &SETUP, false, false, &empty));
        assert!(!Meter::Projected.accepts(&makers, &SETUP, false, false, &empty));
        assert!(Meter::Projected.accepts(&makers, &SETUP, false, false, &RANGE));
        for (profile, contract) in [(Meter::Fixed, &*FIXED), (Meter::Retained, &*RETAINED)] {
            assert!(profile.accepts(&makers, &contract.required, false, false, &contract.seed));
            for missing in &contract.seed {
                let mut seed = contract.seed.clone();
                seed.remove(missing);
                assert!(!profile.accepts(&makers, &contract.required, false, false, &seed));
            }
        }
    }
}
