//! One table inventory feeds the UMS12 schema, initialization and bank
//! phases. Never truncate the diagnostic count along with the runtime slots.
use super::{invalid, objects::Objects, Analysis};
use crate::Failure;
use serde_json::{json, Value};
use ums_galaxy::transfer::modules::Family;

const LIMIT: usize = 8192;

impl Analysis<'_> {
    pub fn tables(&mut self, source: String) -> Result<Value, Failure> {
        let schema = self.objects(source, Objects::TableSchema)?;
        let (keys, families) = serde_json::from_value(schema)
            .map_err(|_| invalid("Invalid Recovery table declarations"))?;
        Ok(plan(keys, families))
    }
}

fn plan(mut keys: Vec<(String, String)>, families: Vec<Family>) -> Value {
    let overflow = keys.len().saturating_sub(LIMIT);
    keys.truncate(LIMIT);
    let mut install = vec![];
    let mut capture = vec![];
    let mut report = vec![];
    if !keys.is_empty() {
        install.extend(
            keys.iter()
                .map(|(key, kind)| format!(r#"UMSX_DeclareTable("{key}",c_dataType{kind});"#)),
        );
        report.push(format!(
            "TableDeclarations\t{}\tGlobal literal keys with explicit absence",
            keys.len()
        ));
        if overflow > 0 {
            report.push(format!(
                "Partial\tDataTable\t{overflow}\tDeclaration limit, live entries only"
            ));
        }
    }
    if !families.is_empty() {
        install.push("ums47StaticKeys=UMSX_DeclaredCount();".into());
        capture.push("UMST47_Save();");
        install.push(r#"UMSX_Bind(17,TriggerCreate("UMST47_Prepare"));"#.into());
        report.push(format!(
            "TableFamilies\t{}\tAST global key prefixes with decimal suffixes",
            families.len()
        ));
    }
    json!({"declarations":keys,"families":families,"install":install,"capture":capture,"report":report})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_keep_the_schema_in_lockstep_with_installation() {
        let keys = (0..LIMIT + 2)
            .map(|i| (format!("Key{i}"), "Int".into()))
            .collect();
        let data = plan(keys, vec![("Level".into(), "Bool".into(), 2)]);
        assert_eq!(data["declarations"].as_array().unwrap().len(), LIMIT);
        assert!(data["report"][1]
            .as_str()
            .unwrap()
            .starts_with("Partial\tDataTable\t2\t"));
        assert_eq!(
            data["install"][LIMIT],
            "ums47StaticKeys=UMSX_DeclaredCount();"
        );
        assert_eq!(data["capture"], json!(["UMST47_Save();"]));
        let empty = plan(vec![], vec![]);
        assert_eq!(empty["report"], json!([]));
        assert_eq!(empty["install"], json!([]));
    }
}
