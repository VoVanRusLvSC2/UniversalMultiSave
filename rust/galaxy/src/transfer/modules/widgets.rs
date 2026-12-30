//! Decide together which widget identities enter the bank and which
//! Galaxy helpers are needed to restore them. A loop payload is meaningful
//! only when its child belongs to an approved repair family.
use crate::{
    field_schema::{Schema, Value},
    transfer::Names,
};

#[derive(Default)]
pub struct Widgets {
    pub indexed: Vec<(String, bool, Vec<String>)>,
    pub scalars: Vec<(String, bool)>,
    pub loops: Vec<(String, Option<String>)>,
    pub moving: Names,
    pub images: Names,
    pub needs_artwork: bool,
    pub grids: bool,
    pub empty: bool,
    pub external: bool,
}

#[derive(Default)]
pub struct Assets {
    pub lines: Vec<&'static str>,
    pub owners: Names,
    pub images: Names,
    pub moving: Names,
}

pub struct Inputs {
    pub region_ids: Value,
    pub named: Value,
    pub ages: Value,
    pub markers: Value,
    pub units: Value,
    pub keys: Value,
    pub circles: Value,
    pub regions: Value,
    pub players: Value,
    pub passive: Value,
    pub transparent: Value,
}

impl Widgets {
    pub fn install(self, schema: &mut Schema, inputs: Inputs) -> Result<Assets, String> {
        let mut out = Assets {
            moving: self.moving,
            ..Assets::default()
        };
        let mut artwork = !self.indexed.is_empty() && self.needs_artwork;
        let mut content = false;
        let mut offsets = false;
        for (path, owned, args) in &self.indexed {
            if *owned {
                out.owners.insert(path.clone());
            }
            for marker in args {
                match marker.as_str() {
                    "@offsetX" | "@offsetY" => offsets = true,
                    "@caption" | "@tint" => content = true,
                    _ => {}
                }
            }
        }
        for (path, owned) in self.scalars {
            if owned {
                out.owners.insert(path);
            }
        }
        for (path, payload) in self.loops {
            out.owners.insert(path);
            match payload.as_deref() {
                Some("@artwork") => artwork = true,
                Some("@caption") => content = true,
                _ => {}
            }
        }
        for (path, _, _) in self.indexed {
            if out.owners.contains(&path) && self.images.contains(&path) {
                out.images.insert(path);
                artwork = true;
            }
        }
        let paths = |names: &Names| Value::List(names.iter().cloned().map(Value::Text).collect());
        schema.slots("owned-layout47", paths(&out.owners))?;
        schema.slots("staged-placement47", paths(&out.moving))?;
        if inputs.named.present() {
            schema.add(
                "startup-areas50",
                &[inputs.region_ids, Value::List(inputs.named.sorted()?)],
            );
        }
        let clocks = inputs.ages.present();
        let passive = inputs.passive.present();
        let transparent = inputs.transparent.present();
        schema.entries("external-clock-age50", inputs.ages)?;
        schema.entries("marker-clock50", inputs.markers)?;
        schema.entries("startup-unit50", inputs.units)?;
        schema.entries("startup-key50", inputs.keys)?;
        schema.entries("event-circles47", inputs.circles)?;
        schema.entries("registered-regions47", inputs.regions)?;
        schema.entries("registered-players47", inputs.players)?;
        schema.entries("passive-layout49", inputs.passive)?;
        schema.entries("transparent-layout49", inputs.transparent)?;
        for (enabled, code) in [
            (self.grids, galaxy!("LibraryLayout")),
            (clocks, crate::transfer::PROVIDER_TIME),
            (clocks, galaxy!("ClockAge50")),
            (self.empty, galaxy!("EmptyControl50")),
            (self.external, galaxy!("ExternalLayout49")),
            (passive, galaxy!("PassiveLayout49")),
            (transparent, galaxy!("TransparentLayout49")),
            (offsets, galaxy!("WidgetOffsets48")),
            (artwork, galaxy!("WidgetArtwork48")),
            (content, galaxy!("WidgetContent48")),
        ] {
            if enabled {
                out.lines.push(code);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> Inputs {
        Inputs {
            region_ids: Value::Null,
            named: Value::Null,
            ages: Value::Null,
            markers: Value::Null,
            units: Value::Null,
            keys: Value::Null,
            circles: Value::Null,
            regions: Value::Null,
            players: Value::Null,
            passive: Value::Null,
            transparent: Value::Null,
        }
    }
    #[test]
    fn only_owned_indexed_images_require_artwork() {
        let widgets = Widgets {
            indexed: vec![
                ("a".into(), false, vec!["@offsetY".into()]),
                ("b".into(), true, vec!["@tint".into()]),
            ],
            scalars: vec![("c".into(), true)],
            images: Names::from(["a".into(), "c".into()]),
            ..Widgets::default()
        };
        let mut schema = Schema::start(Value::List(vec![]), None).unwrap();
        let assets = widgets.install(&mut schema, empty()).unwrap();
        assert_eq!(
            assets.lines,
            [galaxy!("WidgetOffsets48"), galaxy!("WidgetContent48")]
        );
        assert!(assets.images.is_empty());
        assert_eq!(schema.encode(), "([], 'owned-layout47', ('b', 'c'))");
    }
    #[test]
    fn loop_uses_one_helper_per_payload() {
        let widgets = Widgets {
            loops: vec![
                ("a".into(), Some("@artwork".into())),
                ("b".into(), Some("@artwork".into())),
                ("c".into(), Some("@caption".into())),
            ],
            ..Widgets::default()
        };
        let mut hints = empty();
        hints.ages = Value::Map(vec![(Value::Integer(1), Value::Text("timer".into()))]);
        let mut schema = Schema::default();
        let assets = widgets.install(&mut schema, hints).unwrap();
        assert_eq!(
            assets.lines,
            [
                crate::transfer::PROVIDER_TIME,
                galaxy!("ClockAge50"),
                galaxy!("WidgetArtwork48"),
                galaxy!("WidgetContent48")
            ]
        );
        assert_eq!(assets.owners.len(), 3);
    }
}
