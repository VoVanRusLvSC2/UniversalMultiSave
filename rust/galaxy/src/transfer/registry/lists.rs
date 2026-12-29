//! List recipes are shared by direct builders and library-owned controls.
//! Row selection is one-based. Zero means no initial selection. Publication
//! counts row operations completed before the field receives the live ID.
use super::subscriptions::Rows;
use crate::transfer::ascii_json;
use serde_json::{json, Value};

pub struct Recipe {
    pub labels: Vec<String>,
    pub selected: i32,
    pub publication: usize,
    pub layout: Vec<Vec<String>>,
    pub writers: Vec<(String, Value)>,
}

fn valid_writer(scope: &str, value: &Value) -> bool {
    if !matches!(scope, "all" | "event") {
        return false;
    }
    match value {
        Value::String(_) | Value::Null => true,
        Value::Object(o) => {
            o.len() == 2
                && ["lookup", "field"].iter().all(|k| {
                    o.get(*k)
                        .and_then(Value::as_str)
                        .is_some_and(|s| !s.is_empty())
                })
        }
        _ => false,
    }
}

impl Recipe {
    pub fn journal(&self) -> Result<Rows, String> {
        if self.selected < 0
            || self.selected as usize > self.labels.len()
            || self.publication > self.labels.len() + usize::from(self.selected != 0)
        {
            return Err("Invalid initial list selection or publication offset".into());
        }
        let mut writers = Vec::new();
        for (scope, value) in &self.writers {
            if !valid_writer(scope, value) {
                return Err("Invalid list writer scope or localized label".into());
            }
            writers.push(json!([scope, value]));
        }
        Ok(Rows {
            labels: ascii_json(&json!(self.labels)),
            selected: self.selected,
            publication: self.publication,
            layout: (!self.layout.is_empty()).then(|| ascii_json(&json!(self.layout))),
            writers: (!writers.is_empty()).then(|| ascii_json(&Value::Array(writers))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_empty_text_clear_and_localized_lookup_distinct() {
        let mut item = Recipe {
            labels: vec!["".into(), "Игрок🗺".into()],
            selected: 2,
            publication: 3,
            layout: vec![],
            writers: vec![
                ("event".into(), Value::Null),
                ("all".into(), json!("")),
                ("all".into(), json!({"lookup":"gf_text","field":"gv_name"})),
            ],
        };
        let row = item.journal().unwrap();
        assert_eq!(
            row.labels,
            r#"["","\u0418\u0433\u0440\u043e\u043a\ud83d\uddfa"]"#
        );
        assert!(row.layout.is_none());
        assert_eq!(
            row.writers.unwrap(),
            r#"[["event",null],["all",""],["all",{"lookup":"gf_text","field":"gv_name"}]]"#
        );
        item.publication = 4;
        assert!(item.journal().is_err());
        item.publication = 0;
        item.selected = 3;
        assert!(item.journal().is_err());
        item.selected = 0;
        item.writers[0].0 = "unknown".into();
        assert!(item.journal().is_err());
        item.writers[0] = ("all".into(), json!({"field":"missing_lookup"}));
        assert!(item.journal().is_err());
    }
}
