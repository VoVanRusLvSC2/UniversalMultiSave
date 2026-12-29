//! Top-level edits keep the original suspension numbers. An end index is
//! exclusive, so a capture following a branch belongs to the outer block.
use super::{Program, Row};
use crate::frames::visual::sequence::Edits;

fn block(rows: &[Row], start: usize, end: usize) -> Result<Vec<usize>, String> {
    let mut ids = Vec::new();
    let mut i = start;
    while i < end {
        ids.push(i);
        let (key, _, args) = &rows[i];
        if args.is_empty() && *key > 0 {
            if *key <= i || *key > end {
                return Err("Invalid continuation boundary".into());
            }
            i = *key;
        } else {
            i += 1
        }
    }
    Ok(ids)
}

pub fn statement(row: &Row) -> bool {
    row.0 == 0 && row.2.is_empty()
}

impl Program {
    pub fn roots(&self) -> Result<Vec<Option<String>>, String> {
        Ok(block(&self.rows, 0, self.rows.len())?
            .into_iter()
            .map(|i| {
                let row = &self.rows[i];
                statement(row).then(|| row.1.clone())
            })
            .collect())
    }

    /// Keep the compiler's established order for sibling branches. The
    /// adjacent statements of two distinct branches can never form a pair.
    pub fn blocks(&self) -> Result<Vec<Vec<usize>>, String> {
        let mut pending = vec![(0, self.rows.len())];
        let mut out = vec![];
        while let Some((start, end)) = pending.pop() {
            let ids = block(&self.rows, start, end)?;
            for &i in &ids {
                let (key, _, args) = &self.rows[i];
                if *key != 0 && args.is_empty() {
                    pending.push((i + 1, *key))
                }
            }
            out.push(ids);
        }
        Ok(out)
    }

    pub fn apply_panel(&mut self, mut edits: Edits) -> Result<Vec<String>, String> {
        let ids = block(&self.rows, 0, self.rows.len())?;
        for &idx in edits.replacements.keys().chain(edits.insertions.keys()) {
            if !ids.get(idx).is_some_and(|&i| statement(&self.rows[i])) {
                return Err("Cannot pin a non-statement continuation".into());
            }
        }
        let mut shifted = 0;
        let mut rows = Vec::with_capacity(self.rows.len() + edits.insertions.len());
        let mut root = 0;
        for (i, (mut key, mut text, args)) in std::mem::take(&mut self.rows).into_iter().enumerate()
        {
            let top = ids.get(root) == Some(&i);
            if key > 0 && args.is_empty() {
                key += shifted
            }
            if top {
                if let Some(new) = edits.replacements.remove(&root) {
                    text = new
                }
            }
            rows.push((key, text, args));
            if top {
                if let Some(add) = edits.insertions.remove(&root) {
                    rows.push((0, add, vec![]));
                    shifted += 1;
                }
                root += 1;
            }
        }
        self.rows = rows;
        Ok(edits.declarations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shift_subtree_limits_without_renumbering_waits() {
        let mut p = Program {
            rows: vec![
                (0, "create();".into(), vec![]),
                (5, "if(active)".into(), vec![]),
                (4, "while(running)".into(), vec![]),
                (1, "game".into(), vec!["0".into()]),
                (0, "done();".into(), vec![]),
                (0, "exit();".into(), vec![]),
            ],
            ..Default::default()
        };
        let mut edit = Edits::default();
        edit.insertions.insert(0, "capture();".into());
        edit.replacements.insert(2, "release();".into());
        p.apply_panel(edit).unwrap();
        assert_eq!(p.blocks().unwrap(), [vec![0, 1, 2, 6], vec![3, 5], vec![4]]);
        assert_eq!(p.rows[4].0, 1);
        assert_eq!(p.rows[6].1, "release();");
        let mut invalid = Edits::default();
        invalid.insertions.insert(2, "bad();".into());
        assert!(p.apply_panel(invalid).is_err());
    }
}
