//! A list factory builds an empty shell. The live handler fills the rows
//! after publication. Only accept that exact tail in the same worker.
#[derive(Clone, Debug)]
pub struct StaticList {
    pub kind: String,
    labels: Vec<String>,
    selected: usize,
}

impl StaticList {
    pub fn from_rows(rows: &[String], name: &str, kind: &str) -> Option<Self> {
        if !matches!(
            kind,
            "c_triggerControlTypePulldown" | "c_triggerControlTypeListBox"
        ) || name.contains('[')
        {
            return None;
        }
        let mut plans = rows.iter().filter_map(|row| {
            let mut columns = row.split('\t');
            (columns.next()? == "BuilderRows50"
                && columns.next()? == "Control"
                && columns.next()? == name)
                .then_some(columns)
        });
        let mut fields = plans.next()?;
        let selected = fields.next()?.parse().ok()?;
        let labels: Vec<String> = serde_json::from_str(fields.next()?).ok()?;
        if plans.next().is_some()
            || fields.next()? != "0"
            || fields.next().is_some()
            || selected == 0
            || selected > labels.len()
            || labels.len() > 255
        {
            return None;
        }
        Some(Self {
            kind: kind.into(),
            labels,
            selected,
        })
    }

    pub(super) fn end(&self, words: &[&str], mut at: usize) -> Option<usize> {
        for label in &self.labels {
            let ["UMSX_AddItem", "(", "DialogControlLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", "StringExternal", "(", value, ")", ")", ";", ..] =
                words.get(at..)?
            else {
                return None;
            };
            if *value != label || !value.starts_with('"') || !value.ends_with('"') {
                return None;
            }
            at += 16;
        }
        let ["DialogControlSelectItem", "(", "DialogControlLastCreated", "(", ")", ",", "PlayerGroupAll", "(", ")", ",", selected, ")", ";", ..] =
            words.get(at..)?
        else {
            return None;
        };
        (*selected == self.selected.to_string()).then_some(at + 13)
    }
}
