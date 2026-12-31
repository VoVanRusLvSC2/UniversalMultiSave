//! A panel can change the bank layout without changing any public field.
//! Sign the generated row/child code as well as the window entry points.
//! Preserve the emitter's order because it determines which layers overlap.
use ums_galaxy::{
    field_schema::{Schema, Value},
    transfer::registered::panels::hosts::digest,
};

pub(super) fn signature(shells: &[String], code: &[String]) -> Result<Schema, String> {
    let mut schema = Schema::default();
    if shells.is_empty() && code.is_empty() {
        return Ok(schema);
    }
    if shells.is_empty() || code.len() < shells.len() {
        return Err("Incomplete registered panel modules".into());
    }
    let hosts = shells.iter().cloned().map(Value::Text).collect();
    let bodies = code
        .iter()
        .map(|body| digest(body).map(Value::Text))
        .collect::<Result<_, _>>()?;
    schema.add(
        "registered-panels-v1",
        &[Value::List(hosts), Value::List(bodies)],
    );
    Ok(schema)
}

// A direct claim has no Slot47/WasZero49 payload. Changing even one
// index to a frame transfer must reject older banks before world mutation.
pub(super) fn sign_cells(schema: &mut Schema, notes: &[String]) {
    let mut cells: Vec<_> = notes
        .iter()
        .filter_map(|s| s.strip_prefix("FrameCells55\t"))
        .map(|s| Value::Text(s.to_owned()))
        .collect();
    if !cells.is_empty() {
        cells.sort_unstable();
        schema.add("window-cells-v1", &[Value::List(cells)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mixed_cell_contracts_change_the_schema() {
        let key = |notes: &[String]| {
            let mut s = Schema::default();
            sign_cells(&mut s, notes);
            s.key()
        };
        let row = "FrameCells55\tControl\tx[i0]\t7\tint1\tc_triggerControlTypeLabel\t0\tx[1]=2"
            .to_string();
        let other = row.replace("x[1]", "x[2]");
        assert_eq!(key(&[]), key(&["DirectClaim48\tControl\tx[i0]".into()]));
        let first = key(std::slice::from_ref(&row));
        assert_ne!(first, key(&[]));
        assert_ne!(first, key(std::slice::from_ref(&other)));
        assert_ne!(first, key(&[row.replace("=2", "=4")]));
        assert_eq!(key(&[row.clone(), other.clone()]), key(&[other, row]));
    }

    #[test]
    fn layout_is_part_of_the_binding_even_if_the_handles_are_unchanged() {
        let key = |host: &str, body: &str| {
            let code = [body.to_owned(), "bool Panel() { return Rows(); }".into()];
            let mut s = Schema::default();
            s.append(&signature(&[host.into()], &code).unwrap());
            s.key()
        };
        let rows = "bool Rows() { return Read(2); }";
        let base = key("host", rows);
        assert_eq!(
            base,
            key("host", "bool Rows(){ /* seats */ return Read(2);}")
        );
        assert_ne!(base, key("alias", rows));
        assert_ne!(base, key("host", "bool Rows() { return Read(3); }"));
    }

    #[test]
    fn missing_code_fails_and_no_panels_keeps_the_old_signature() {
        assert!(signature(&["host".into()], &[]).is_err());
        let mut s = Schema::default();
        s.add("existing", &[]);
        let before = s.key();
        s.append(&signature(&[], &[]).unwrap());
        assert_eq!(before, s.key());
    }
}
