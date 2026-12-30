//! Placement defaults come from the original Objects component. Dynamic state
//! is keyed by placement ID, never by the live actor handle or command text.
use crate::keys::fingerprint;
use std::collections::{BTreeMap, BTreeSet};

pub mod fields;
mod packed;
pub use packed::verify;

pub type Values = BTreeMap<i32, String>;
pub type Origins = BTreeMap<i32, [String; 2]>;

#[derive(Default)]
pub struct Defaults {
    pub coordinates: BTreeMap<i32, [String; 3]>,
    pub tints: Values,
}

fn digits(s: &str, limit: usize) -> bool {
    !s.is_empty() && s.len() <= limit && s.bytes().all(|b| b.is_ascii_digit())
}
fn decimal(s: &str, limit: usize) -> bool {
    let (a, b) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    digits(a, limit) && b.is_none_or(|v| digits(v, 6))
}
pub fn coordinate(value: &str) -> bool {
    let magnitude = value.strip_prefix('-').unwrap_or(value);
    decimal(magnitude, 6)
        && (!magnitude.starts_with('0') || magnitude == "0" || magnitude.starts_with("0."))
        && magnitude.parse::<f64>().is_ok_and(|v| v < 524288.0)
}
pub fn tint(value: &str) -> bool {
    let Some((rgb, hdr)) = value.split_once(' ') else {
        return false;
    };
    let mut parts = rgb.split(',');
    decimal(hdr, 3)
        && (0..3).all(|_| {
            parts
                .next()
                .is_some_and(|s| digits(s, 3) && s.parse::<u8>().is_ok())
        })
        && parts.next().is_none()
}

#[derive(Default)]
pub struct Journal {
    pub ids: BTreeSet<i32>,
    pub commands: Vec<String>,
    pub tints: Option<Values>,
    pub heights: Values,
    pub origins: Origins,
    pub moves: Vec<i32>,
    pub direct: Vec<i32>,
}
fn join(items: impl Iterator<Item = String>, sep: &str) -> String {
    items.collect::<Vec<_>>().join(sep)
}
fn csv(ids: &[i32]) -> String {
    if ids.is_empty() {
        "-".into()
    } else {
        join(ids.iter().map(i32::to_string), ",")
    }
}
fn table(data: &Values, sep: &str) -> String {
    if data.is_empty() {
        "-".into()
    } else {
        join(data.iter().map(|(id, v)| format!("{id}:{v}")), sep)
    }
}
fn defaults(data: &Values) -> String {
    join(
        data.iter()
            .map(|(id, value)| format!("    if (placed=={id}) {{ return \"{value}\"; }}")),
        "\n",
    )
}

impl Journal {
    pub fn report(&self, sites: usize) -> String {
        let mut note=format!("EstimatedDoodad\t{sites}\t{} verified placement IDs\tObserved placement actions only. Phase and prior unobserved values unavailable.\nDoodadJournal50\t{}\n",self.ids.len(),self.commands.len());
        if let Some(colors) = &self.tints {
            note += &format!("DoodadTint50\t{}\n", table(colors, ";"));
        }
        if !self.moves.is_empty() {
            let origin = join(
                self.origins
                    .iter()
                    .map(|(id, [x, y])| format!("{id}:{x}:{y}")),
                ",",
            );
            note += &format!("DoodadPosition50\t{}\t{origin}\n", csv(&self.moves));
        }
        if !self.direct.is_empty() || !self.heights.is_empty() {
            note += &format!(
                "DoodadHeight50\t{}\t{}\n",
                csv(&self.direct),
                table(&self.heights, ",")
            );
        }
        note
    }

    fn play(&self) -> String {
        join(self.commands.iter().enumerate().map(|(n,cmd)|format!("    if (action=={}) {{ libNtve_gf_PlayAnimation(ActorFromDoodad(site),{cmd}); }}",n+1)),"\n")
    }

    fn namespace(&self, play: &str) -> String {
        // Preserve the original bank key, including numeric key order and
        // JSON separators. Tint syntax admits only decimal numbers and RGB.
        let mut material = play.to_owned();
        if let Some(values) = self.tints.as_ref().filter(|v| !v.is_empty()) {
            material.push('{');
            material += &join(
                values.iter().map(|(id, t)| format!("\"{id}\": \"{t}\"")),
                ", ",
            );
            material.push('}');
        }
        format!("UMS.DD47.{}.", &fingerprint(&material)[..12])
    }

    fn preflight(&self, colors: bool) -> String {
        let check = if self.tints.is_some() {
            galaxy!("DoodadTintCheck50")
        } else {
            ""
        };
        let tint = if colors {
            r#"DataTableValueExists(true,k+"C") && UMSD49_PlacementTint(placed)!="""#
        } else {
            "false"
        };
        let z = if self.heights.is_empty() {
            "false"
        } else {
            r#"DataTableValueExists(true,k+"Z") && UMSD47_PlacementHeight(placed)!="""#
        };
        galaxy!("DoodadValidate50")
            .replace("@actions", &self.commands.len().to_string())
            .replace("@checkTint", check)
            .replace("@tintReset", tint)
            .replace("@heightReset", z)
    }

    pub fn emit(&self) -> (String, String) {
        let lookup = join(
            self.ids.iter().map(|id| {
                format!("    if (site==DoodadFromId({id})) {{ return \"UMS.DD47.{id}\"; }}")
            }),
            "\n",
        );
        let calls = join(
            self.ids
                .iter()
                .map(|id| format!("    UMSD47_One({id},save);")),
            "\n",
        );
        let guards = join(
            self.ids.iter().map(|id| {
                format!(
                    "        if (!UMSD50_Valid({id},{})) {{ return; }}",
                    self.origins.contains_key(id)
                )
            }),
            "\n",
        );
        let mut hooks = galaxy!("DoodadActions").replace("@lookup", &lookup);
        let mut io = galaxy!("DoodadReplay").replace("@ids", &calls);
        let (save, load, condition) = if self.tints.is_some() {
            hooks += "\n";
            hooks += galaxy!("DoodadTint");
            (
                galaxy!("DoodadTintSave"),
                galaxy!("DoodadTintLoad"),
                r#" || UMS_LoadBool(k+"T")"#,
            )
        } else {
            ("", "", "")
        };
        io = io
            .replace("@saveTint", save)
            .replace("@loadTint", load)
            .replace(
                "@heightCheck",
                if self.heights.is_empty() {
                    ""
                } else {
                    galaxy!("DoodadHeightCheck51")
                },
            )
            .replace("@tintTarget", condition);
        let colors = self.tints.as_ref().filter(|t| !t.is_empty());
        if let Some(colors) = colors {
            io = galaxy!("PlacementTint49").replace("@overrides", &defaults(colors)) + "\n" + &io;
        }
        io = io.replace(
            "@resetTint",
            if colors.is_some() {
                galaxy!("ResetPlacementTint49")
            } else {
                ""
            },
        );
        if !self.origins.is_empty() {
            hooks += "\n";
            hooks += galaxy!("DoodadMove50");
            io = galaxy!("DoodadPosition50").to_owned() + "\n" + &io;
        }
        let positions = join(
            self.origins
                .iter()
                .map(|(id, [x, y])| format!("    UMSD47_Position({id},{x},{y},save);")),
            "\n",
        );
        io = io.replace("@positions", &positions);
        if !self.heights.is_empty() {
            io = galaxy!("PlacementHeight50").replace("@defaults", &defaults(&self.heights))
                + "\n"
                + &io;
        }
        io = io
            .replace(
                "@resetHeight",
                if self.heights.is_empty() {
                    ""
                } else {
                    galaxy!("ResetPlacementHeight50")
                },
            )
            .replace("@validationBody", &self.preflight(colors.is_some()))
            .replace("@validate", &format!("    if (!save) {{\n{guards}\n    }}"));
        let play = self.play();
        let prefix = self.namespace(&play);
        // Insert commands last. A quoted label can itself contain a marker.
        let finish = |s: String| s.replace("UMS.DD47.", &prefix).replace("@play", &play);
        (finish(hooks), finish(io))
    }
}
