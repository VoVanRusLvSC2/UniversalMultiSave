//! Bind delayed score tables to the same anonymous control journal as other
//! ordered windows. Match the whole lowered publication before adding tags.
use super::super::{surface, Owner};
use super::{address, binding_key, Projected, Syntax};
use ums_galaxy::frames::CAPACITY;

const LABEL: &str = "c_triggerControlTypeLabel";

#[derive(Default)]
pub(in crate::coverage::handlers::native) struct PlayerRows {
    pub owner: String,
    pub columns: Vec<String>,
    pub updates: std::collections::BTreeSet<String>,
    pub axis: String,
    pub worker: u32,
    pub width: usize,
    pub titles: usize,
    pub signature: Vec<String>,
    pub markers: Vec<(usize, String)>,
}

impl Projected {
    pub(in crate::coverage::handlers::native) fn bind_player_rows(
        &mut self,
        mut table: PlayerRows,
        script: &str,
    ) -> Result<bool, String> {
        let frames = Syntax::parse(script)?;
        let Some(marks) = table.locate(&frames) else {
            return Ok(false);
        };
        table.markers = marks;
        let parent = &table.owner;
        if self.kind(parent).is_some() || table.columns.iter().any(|c| self.kind(c).is_some()) {
            return Ok(false);
        }
        // This graph root is discovered after the initial window pass.
        // Emit the same saved-slot guard as an ordinary projected window.
        let (checks, notes) = ums_galaxy::transfer::window_slots::emit(
            &vec![(parent.clone(), "Dialog".into(), vec![])],
            &[parent.clone()].into_iter().collect(),
        );
        self.checks.extend(checks);
        self.notes.extend(notes);
        self.windows.insert(
            parent.clone(),
            surface::Dialog {
                window: true,
                ..Default::default()
            },
        );
        self.notes.extend([
            format!("WindowRoot49\tDialog\t{parent}\t{}",table.columns.len()),
            format!("Supported\tDialog\t{parent}\tDelayed player rows. Verified window, saved roster, headers and draw order."),
        ]);
        for column in &table.columns {
            let owner = Owner {
                parent: parent.clone(),
                kind: Some(LABEL.into()),
                profile: true,
                edge: Some(address(parent, "Dialog", "i0")),
                ..Default::default()
            };
            let control = surface::Control {
                position: Some(surface::Position {
                    native: LABEL.into(),
                    owner: parent.clone(),
                    profile: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            self.controls.insert(column.clone(), (owner, control));
            self.dependencies
                .push((column.clone(), vec![parent.clone()]));
            let writes = if table.updates.contains(column) {
                "libNtve_gf_SetDialogItemText"
            } else {
                "-"
            };
            self.notes.extend([
                format!("WindowEdge49\tControl\t{column}\t{parent}\t{parent}"),
                format!("LiveOwnerCheck\tControl\t{column}\t{parent}"),
                format!("LiveControl48\tControl\t{column}\t{parent}\t{LABEL}"),
                format!("StockPosition\tControl\t{column}"),
                format!("GraphControl49\tControl\t{column}\t{parent}\tLabel\tlibNtve_gf_CreateDialogItemLabel\t{writes}\t-"),
                format!("Supported\tControl\t{column}\tProjected stock control. Delayed player column under {parent}. Occupancy, owner and per-player properties checked. Localized text verified by payload presence only.")
            ]);
        }
        self.modules.extend(
            [
                template!("WindowGraph49"),
                template!("LiveOwner"),
                template!("ForgetControl"),
                template!("LiveControl48"),
                template!("StockPosition"),
                template!("GraphControl49"),
            ]
            .map(str::to_owned),
        );
        self.players.push(table);
        Ok(true)
    }
}

impl PlayerRows {
    fn address(&self, index: usize, axis: &str) -> String {
        let owner = binding_key(&self.owner, "Dialog");
        let suffix = if index == self.titles {
            format!(r#"+"_"+IntToString({axis})"#)
        } else {
            String::new()
        };
        format!(r#""{owner}m{index}"{suffix}"#)
    }
    fn locate(&self, frames: &Syntax<'_>) -> Option<Vec<(usize, String)>> {
        let items = &frames.items;
        let mut starts = items.iter().enumerate().filter(|(i, t)| {
            t.text == "DialogCreate"
                && items
                    .get(*i..*i + self.signature.len())
                    .is_some_and(|body| {
                        body.iter().zip(&self.signature).all(|(item, word)| {
                            item.text == word
                                || (item.text == "UMSX_libNtve_gf_CreateDialogItemLabel"
                                    && word == "libNtve_gf_CreateDialogItemLabel")
                        })
                    })
        });
        let (start, _) = starts.next()?;
        if starts.next().is_some() {
            return None;
        }
        let mut marks = vec![];
        let calls = frames
            .calls("UMSX_libNtve_gf_CreateDialogItemLabel")
            .filter(|c| c.index >= start && c.index < start + self.signature.len())
            .collect::<Vec<_>>();
        if calls.len() != self.titles + 1 + self.columns.len() {
            return None;
        }
        for (i, c) in calls.iter().take(self.titles + 1).enumerate() {
            let key = self.address(i, &self.axis);
            let stop = items.get(c.after)?;
            if stop.text != ";" {
                return None;
            }
            marks.push((
                stop.end,
                format!(
                    r#" DataTableSetInt(true,"UMS.ordered."+{key},DialogControlLastCreated());"#
                ),
            ));
        }
        Some(marks)
    }

    pub(super) fn code(&self) -> String {
        let parent = &self.owner;
        let member = |live: &str, key: String, id: &str, hidden: bool| {
            format!("if (!UMSF50_OrderedChild(umsRowPass,{parent},{live},{key},{id},{LABEL},{hidden})) {{ return false; }}")
        };
        let headers = (0..self.titles)
            .map(|i| member("umsRowLive", self.address(i, ""), "0", true))
            .collect::<Vec<_>>();
        let mut columns = vec![member(
            "umsRowPresent",
            self.address(self.titles, "umsRowSeat"),
            "0",
            true,
        )];
        for path in &self.columns {
            let key = address(path, "Control", "umsRowSeat");
            let id = path.replace("[i0]", "[umsRowSeat]");
            columns.push(member("umsRowPresent", key.clone(), &id, false));
            columns.push(format!(
                r#"if (umsRowPass==2) {{ {id}=DataTableGetInt(true,"UMS.ordered."+{key}); }}"#
            ));
        }
        template!("PlayerRows54")
            .replace("@headers", &headers.join("\n    "))
            .replace("@columns", &columns.join("\n        "))
            .replace("@key", &binding_key(parent, "Dialog"))
            .replace("@owner", parent)
            .replace("@width", &self.width.to_string())
            .replace("@first", self.columns[0].strip_suffix("[i0]").unwrap())
            .replace("@worker", &self.worker.to_string())
            .replace("@capacity", &CAPACITY.to_string())
    }

    pub(super) fn install(&self, lines: &mut Vec<String>, report: &mut Vec<String>) -> String {
        let key = binding_key(&self.owner, "Dialog");
        let name = format!("UMSF54_PlayerRows{key}");
        lines.push(self.code());
        report.push(format!(
            "PlayerRows54\tDialog\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.owner,
            self.width,
            self.worker,
            self.titles,
            self.axis,
            self.columns.join(","),
            self.columns
                .iter()
                .map(|field| if self.updates.contains(field) {
                    '1'
                } else {
                    '0'
                })
                .collect::<String>()
        ));
        name
    }
}
