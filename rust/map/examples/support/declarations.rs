//! Rebuild the declaration inventory without querying the Galaxy VM.
use serde_json::Value;
use std::io;
use ums_galaxy::inventory::policy::{Declarations, Field};

pub fn read(data: &Value) -> io::Result<(Vec<Field>, Declarations)> {
    let mut decl = Declarations {
        expanded: true,
        unused: serde_json::from_value(data["fieldInventory"]["unusedMembers"].clone())?,
        stock: serde_json::from_value(data["fieldInventory"]["stock"].clone())?,
        pins: serde_json::from_value(data["editorStorage"]["pins"].clone())?,
        hints: serde_json::from_value(data["fieldInventory"]["hints"].clone())?,
        ..Default::default()
    };
    let mut fields = vec![];
    for section in ["editorStorage", "scriptStorage"] {
        let rows: Vec<ums_galaxy::storage::Field> =
            serde_json::from_value(data[section]["fields"].clone())?;
        for (path, kind, axes) in rows {
            if section == "scriptStorage" {
                decl.exports.insert(path.clone());
            }
            fields.push(Field { path, kind, axes });
        }
    }
    Ok((fields, decl))
}
