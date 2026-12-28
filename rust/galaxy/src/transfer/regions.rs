//! Resolve one geometry recipe for both bank validation and reconstruction.
use super::{binding_key, Plan, Row, Statement};

enum Geometry<'a> {
    Mixed,
    Scope,
    Family(String),
    Union,
    Shape(&'a str, bool),
}
impl Geometry<'_> {
    fn parse(recipe: &str) -> Result<Self, String> {
        Ok(if recipe.starts_with("MixedRect49:") {
            Self::Mixed
        } else if recipe.starts_with("Scope50:") {
            Self::Scope
        } else if recipe.starts_with("Family50:") {
            let parts: Vec<_> = recipe.split(':').collect();
            let [_, constructor, base, offset, _, end] = parts.as_slice() else {
                return Err(format!("invalid area recipe {recipe}"));
            };
            Self::Family(format!(
                "{base},{offset}+i0,{end},{}",
                *constructor == "RegionCircle"
            ))
        } else if recipe.starts_with("Union49:") {
            Self::Union
        } else {
            Self::Shape(
                if recipe.ends_with("Attached") {
                    "AttachedShape"
                } else {
                    "Shape"
                },
                recipe.starts_with("RegionCircle"),
            )
        })
    }
    fn check(&self, key: &str) -> String {
        match self {
            Self::Mixed => format!("UMSF49_MixedValid{key}(k)"),
            Self::Scope => format!("UMSF50_ScopeCheck{key}(k)"),
            Self::Family(args) => format!("UMSF50_CheckArea(k,{args})"),
            Self::Union => "UMSF47_ValidShape(k,false)".into(),
            Self::Shape(s, c) => format!("UMSF47_Valid{s}(k,{c})"),
        }
    }
    fn emit(&self, row: &Row) -> String {
        let v = &row.field;
        let key = &row.key;
        match (self, row.save()) {
            (Self::Mixed, true) => format!("UMSF49_MixedSave{key}(k,{v});"),
            (Self::Mixed, false) => format!("{v}=UMSF49_MixedLoad{key}(k,{v});"),
            (Self::Scope, true) => format!("UMSF50_ScopeSave{key}(k,{v});"),
            (Self::Scope, false) => format!("{v}=UMSF50_ScopeLoad{key}(k,{v});"),
            (Self::Family(args), true) => format!("UMSF50_SaveArea(k,{v},{args});"),
            (Self::Family(args), false) => format!("{v}=UMSF50_LoadArea(k,{v},{args});"),
            (Self::Union, true) => format!("UMSF47_SaveShape(k,{v},false);"),
            (Self::Union, false) => format!(
                "{v}=UMSF49_Union{}(k,{v});",
                binding_key(&row.path, "region")
            ),
            (Self::Shape(s, c), true) => format!("UMSF47_Save{s}(k,{v},{c});"),
            (Self::Shape(s, c), false) => format!("{v}=UMSF47_Rebuild{s}(k,{c},{v});"),
        }
    }
}

impl Plan {
    pub(super) fn valid(&self, row: &Row) -> Result<String, String> {
        let v = &row.field;
        let t = &row.kind;
        Ok(if let Some(recipe) = self.geometries.get(&row.path) {
            Geometry::parse(recipe)?.check(&row.key)
        } else if self.placed_fields.contains(&row.path) {
            if self.startup_fields.contains(&row.path) {
                format!(
                    "({v}!=null && UMS_LoadInt(k)==UMSF47_RegionKey({v}) && UMS47_regionValid(k))"
                )
            } else {
                "(UMS_LoadInt(k)>0 && UMS47_regionValid(k))".into()
            }
        } else if t == "bank" {
            format!("UMS47_bankValid(k,{v})")
        } else {
            format!("UMS47_{t}Valid(k)")
        })
    }
    pub(super) fn region(&self, row: &Row, out: &mut Statement) -> Result<Option<String>, String> {
        let v = &row.field;
        let save = row.save();
        let path = &row.path;
        if let Some(recipe) = self.geometries.get(path) {
            return Ok(Some(Geometry::parse(recipe)?.emit(row)));
        }
        if let Some(codes) = self.region_args.get(path) {
            // A forwarded argument owns the identity only. Its source owns the geometry.
            let guard = |body: &str, read: &str| {
                let valid = std::iter::once(&1)
                    .chain(codes)
                    .map(|n| format!("{read}=={n}"))
                    .collect::<Vec<_>>()
                    .join(" || ");
                body.trim().replace("@valid", &valid).replace("@field", v)
            };
            return Ok(Some(if save {
                out.checks.extend([
                    row.key_line.clone(),
                    guard(galaxy!("RegionArgumentCheck49"), "UMS_LoadInt(k)"),
                ]);
                guard(
                    galaxy!("RegionArgumentSave49"),
                    &format!("UMSF47_RegionKey({v})"),
                )
            } else {
                guard(galaxy!("RegionArgumentLoad49"), "UMS_LoadInt(k)")
            }));
        }
        if self.placed_fields.contains(path) {
            let mut template = if save {
                galaxy!("PlacedFieldSave")
            } else {
                galaxy!("PlacedFieldRestore")
            }
            .trim()
            .replace("@field", v);
            if save && self.startup_fields.contains(path) {
                template = template.replace("==0)", "<=1)");
            }
            return Ok(Some(template));
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn family_guard_and_rebuild_share_bounds() {
        let g = Geometry::parse("Family50:RegionCircle:40:2:8:10").unwrap();
        let row = Plan::default()
            .row(
                "cells[i0]",
                "region",
                vec![("i0".into(), "8".into())],
                super::super::Phase::Restore,
            )
            .unwrap();
        for code in [g.check(&row.key), g.emit(&row)] {
            assert!(code.contains("40,2+i0,10,true"))
        }
        assert!(Geometry::parse("Family50:missing").is_err());
    }
}
