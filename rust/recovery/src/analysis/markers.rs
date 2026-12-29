//! Inventory and evidence for map markers. Array construction, campaign
//! shells and strict readback share one Recovery session and query cache.
use super::{input, Analysis};
use crate::{Failure, Scalar};
use std::collections::HashSet;
use ums_galaxy::{
    markers::{self, edits, Creation, Inventory},
    transfer::Names,
};

#[derive(Default)]
pub struct Plan {
    pub fields: Vec<Creation>,
    pub checked: Names,
    pub finite: Names,
}

#[derive(Clone, Copy)]
pub enum Mode {
    Discover,
    Strict,
    Readback,
}

impl Analysis<'_> {
    pub fn marker_inventory(
        &mut self,
        source: &str,
        scalar: bool,
        mode: Mode,
    ) -> Result<Inventory, Failure> {
        if !source.contains("libNtve_gf_CreatePingFacingAngle") {
            return Ok(Inventory::default());
        }
        let strict = match mode {
            Mode::Readback => Scalar::Text("readback".into()),
            Mode::Strict => Scalar::Boolean(true),
            Mode::Discover => Scalar::Boolean(false),
        };
        let sites = self.request(
            "umsPingArrays",
            &[
                Scalar::Text(input(source.to_owned())),
                Scalar::Boolean(scalar),
                strict,
            ],
        )?;
        let rows = serde_json::from_str(sites.as_deref().unwrap_or("[]"))
            .map_err(|e| Failure::Query(e.to_string()))?;
        Ok(markers::inventory(rows, scalar))
    }

    pub fn marker_plan(&mut self, source: &str) -> Result<Plan, Failure> {
        let scalar = self.marker_inventory(source, true, Mode::Discover)?;
        let mut campaign: Vec<Creation> = vec![];
        let mut checked = HashSet::new();
        if source.contains("libVCMI_gf_CreateObjectivePing") || source.contains("PingCreate") {
            let mut args = vec![Scalar::Text(input(source.to_owned()))];
            let records = self.request("umsCampaignPings", &args)?;
            campaign = serde_json::from_str(records.as_deref().unwrap_or("[]"))
                .map_err(|e| Failure::Query(e.to_string()))?;
            if campaign.iter().any(|(name, _)| name.contains('[')) {
                args.push(Scalar::Boolean(true));
                let rows = self.request("umsCampaignPings", &args)?;
                checked = serde_json::from_str(rows.as_deref().unwrap_or("[]"))
                    .map_err(|e| Failure::Query(e.to_string()))?;
            }
        }
        let arrays = self.marker_inventory(source, false, Mode::Discover)?;
        let fields = markers::merge(scalar.calls, campaign, arrays.calls);
        if fields.is_empty() {
            return Ok(Plan::default());
        }
        // A parse error is not proof of the absence of a mass destruction.
        if source.contains("PingDestroyAll")
            && !self
                .calls(source.to_owned(), vec!["PingDestroyAll".into()], true)?
                .as_array()
                .is_some_and(Vec::is_empty)
        {
            return Ok(Plan::default());
        }
        let proof = self.marker_inventory(source, true, Mode::Readback)?;
        checked.extend(proof.calls.into_iter().map(|(name, _)| name));
        let finite = proof.timed.into_iter().map(|row| row.0).collect();
        Ok(Plan {
            fields,
            checked,
            finite,
        })
    }

    /// Discover publication sites on the transformed units. Offsets from the
    /// original AST cannot be reused after extracting wait workers.
    pub fn marker_clocks(
        &mut self,
        original: &str,
        units: [String; 2],
        libraries: &[String],
        fields: &Names,
        existing: usize,
    ) -> Result<edits::Publication, Failure> {
        let skip = |units| {
            Ok(edits::Publication {
                units,
                clocks: vec![],
            })
        };
        if fields.is_empty()
            || units
                .iter()
                .chain(libraries)
                .any(|s| s.contains("UMSP50_") || s.contains("umsp50"))
        {
            return skip(units);
        }
        let timers: edits::Timings = self
            .marker_inventory(original, true, Mode::Readback)?
            .timed
            .into_iter()
            .filter(|(name, _, _)| fields.contains(name))
            .map(|(name, span, model)| (name, (span, model)))
            .collect();
        if timers.is_empty() {
            return skip(units);
        }
        let mut sites = [vec![], vec![]];
        for (src, rows) in units.iter().zip(&mut sites) {
            if !src.contains("PingLastCreated") {
                continue;
            }
            let value = self.calls(src.clone(), vec!["PingLastCreated".into()], true)?;
            // A parse error in either component could conceal a second writer.
            if value.is_null() {
                return skip(units);
            }
            *rows = serde_json::from_value(value).map_err(|e| Failure::Query(e.to_string()))?;
        }
        edits::publications(units, libraries, sites, timers, existing).map_err(Failure::Query)
    }

    pub fn marker_drops(&mut self, source: &str, fields: &[String]) -> Result<String, Failure> {
        if !source.contains("PingDestroy") {
            return Ok(source.into());
        }
        let arrays: Names = fields
            .iter()
            .filter_map(|s| array_name(s).map(str::to_owned))
            .collect();
        if arrays.is_empty() {
            return Ok(source.into());
        }
        let text = Scalar::Text(input(source.to_owned()));
        let Some(raw) = self.request("umsPingDrops", std::slice::from_ref(&text))? else {
            return Ok(source.into());
        };
        let Scalar::Text(parsed) = text else {
            unreachable!()
        };
        let calls = serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))?;
        edits::release(source, &parsed, &arrays, calls).map_err(Failure::Query)
    }
}

fn array_name(field: &str) -> Option<&str> {
    let (base, index) = field.strip_suffix(']')?.split_once('[')?;
    let name = base.strip_prefix("gv_")?;
    (!name.is_empty()
        && name.chars().all(|c| c == '_' || c.is_alphanumeric())
        && !index.is_empty()
        && index.bytes().all(|n| n.is_ascii_digit()))
    .then_some(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_direct_marker_cells_own_a_drop_helper() {
        assert_eq!(array_name("gv_table[12]"), Some("gv_table"));
        for field in [
            "gv_[]",
            "lv_local[3]",
            "gv_t[1][2]",
            "gv_t[x]",
            "gv_t[Next()]",
            "gv_t.lv_a[3]",
        ] {
            assert_eq!(array_name(field), None);
        }
    }
}
