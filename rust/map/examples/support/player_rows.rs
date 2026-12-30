//! Validate both the packed publication sites and the complete row replay.
use super::{invalid, io, ordered::once, phases::stream};
use std::collections::BTreeSet;
use ums_galaxy::{frames::CAPACITY, keys::binding_key};

struct Table<'a> {
    parent: &'a str,
    width: usize,
    titles: usize,
    worker: u32,
    axis: &'a str,
    fields: Vec<&'a str>,
}

impl Table<'_> {
    fn replay(&self) -> String {
        let owner = self.parent;
        let key = binding_key(owner, "Dialog");
        let titles = self.titles;
        let heading = |i| {
            format!(
                r#"if(!UMSF50_OrderedChild(umsRowPass,{owner},umsRowLive,"{key}m{i}",0,c_triggerControlTypeLabel,true)){{return false;}}"#
            )
        };
        let mut row = format!(
            r#"if(!UMSF50_OrderedChild(umsRowPass,{owner},umsRowPresent,"{key}m{titles}"+"_"+IntToString(umsRowSeat),0,c_triggerControlTypeLabel,true)){{return false;}}"#
        );
        for path in &self.fields {
            let item = binding_key(path, "Control");
            let id = path.replace("[i0]", "[umsRowSeat]");
            row += &format!(
                r#"
                if(!UMSF50_OrderedChild(umsRowPass,{owner},umsRowPresent,"{item}"+"_"+IntToString(umsRowSeat),{id},c_triggerControlTypeLabel,false)){{return false;}}
                if(umsRowPass==2){{{id}=DataTableGetInt(true,"UMS.ordered."+"{item}"+"_"+IntToString(umsRowSeat));}}"#
            );
        }
        include_str!("../../../../src/ums_scenario/galaxy/PlayerRows54.galaxy")
            .replace("@headers", &(0..titles).map(heading).collect::<String>())
            .replace("@columns", &row)
            .replace("@key", &key)
            .replace("@owner", owner)
            .replace("@width", &self.width.to_string())
            .replace("@first", self.fields[0].strip_suffix("[i0]").unwrap())
            .replace("@worker", &self.worker.to_string())
            .replace("@capacity", &CAPACITY.to_string())
    }

    fn verify(&self, words: &[&str]) -> io::Result<()> {
        let owner = self.parent;
        let key = binding_key(owner, "Dialog");
        let axis = self.axis;
        once(words, &self.replay())?;
        super::ordered::family_phases(words, &format!("UMSF54_PlayerRows{key}"))?;
        once(words, &format!("UMSW_Park({},1,", self.worker))?;
        let mut after = 0;
        let start = format!("UMSX_libNtve_gf_CreateDialogItemLabel({owner},");
        let prefix = stream(&start)?;
        for n in 0..=self.titles {
            let suffix = if n == self.titles {
                format!(r#"+"_"+IntToString({axis})"#)
            } else {
                String::new()
            };
            let marker = format!(
                r#"DataTableSetInt(true,"UMS.ordered."+"{key}m{n}"{suffix},DialogControlLastCreated());"#
            );
            let at = once(words, &marker)?;
            if at < after + 2 || words[at - 2..at] != [")", ";"] {
                return Err(invalid("Unattached row marker"));
            }
            let last = &words[after..at - 1];
            let line = last
                .rsplit(|t| matches!(*t, ";" | "{" | "}"))
                .next()
                .unwrap_or_default();
            if !line.starts_with(&prefix) {
                return Err(invalid("Wrong row constructor"));
            }
            after = at + stream(&marker)?.len();
        }
        for field in &self.fields {
            if !words[after..].starts_with(&prefix) {
                return Err(invalid("Missing named column"));
            }
            let assignment =
                field.replace("[i0]", &format!("[{axis}]")) + "=DialogControlLastCreated();";
            let code = stream(&assignment)?;
            after += words[after..]
                .iter()
                .position(|t| *t == ";")
                .ok_or_else(|| invalid("Unterminated label"))?
                + 1;
            if !words[after..].starts_with(&code) {
                return Err(invalid("Wrong column publication"));
            }
            after += code.len();
        }
        Ok(())
    }
}

pub(super) fn verify(words: &[&str], rows: &[String]) -> io::Result<()> {
    let mut helpers = BTreeSet::new();
    let mut verdicts = BTreeSet::new();
    let mut fields = BTreeSet::new();
    for row in rows {
        let c = row.split('\t').collect::<Vec<_>>();
        match c.as_slice() {
            ["Supported", role, path, reason]
                if reason.starts_with("Delayed player rows.")
                    || reason.starts_with("Projected stock control. Delayed player column ") =>
            {
                if !verdicts.insert((*role, *path)) {
                    return Err(invalid("Repeated player table verdict"));
                }
            }
            ["PlayerRows54", "Dialog", parent, width, worker, titles, axis, list, updates] => {
                let table = Table {
                    parent,
                    width: width.parse().unwrap_or(0),
                    worker: worker.parse().unwrap_or(0),
                    titles: titles.parse().unwrap_or(0),
                    axis,
                    fields: list.split(',').collect(),
                };
                if parent.is_empty()
                    || parent.contains(['.', '['])
                    || !(2..=30).contains(&table.width)
                    || table.worker == 0
                    || table.titles == 0
                    || table.titles > words.len() / 2
                    || axis.is_empty()
                    || !fields.insert(("Dialog", *parent))
                    || table.fields.iter().any(|field| {
                        !field.ends_with("[i0]") || !fields.insert(("Control", *field))
                    })
                {
                    return Err(invalid("Invalid player table descriptor"));
                }
                if updates.len() != table.fields.len() {
                    return Err(invalid("Missing column writes"));
                }
                for (field, flag) in table.fields.iter().zip(updates.bytes()) {
                    let base = field.strip_suffix("[i0]").unwrap();
                    let observed = words
                        .windows(4)
                        .any(|s| s == ["UMSX_libNtve_gf_SetDialogItemText", "(", base, "["]);
                    if flag != if observed { b'1' } else { b'0' } {
                        return Err(invalid("Player text update and receipt disagree"));
                    }
                    let writes = if observed {
                        "libNtve_gf_SetDialogItemText"
                    } else {
                        "-"
                    };
                    let prefix = format!("GraphControl49\tControl\t{field}\t");
                    let profile = format!(
                        "{prefix}{parent}\tLabel\tlibNtve_gf_CreateDialogItemLabel\t{writes}\t-"
                    );
                    if rows
                        .iter()
                        .filter(|row| row.starts_with(&prefix))
                        .ne(std::iter::once(&profile))
                    {
                        return Err(invalid(
                            "Missing or conflicting graph profile for player column",
                        ));
                    }
                }
                table.verify(words)?;
                let k = binding_key(parent, "Dialog");
                helpers.extend([
                    format!("UMSF54_PlayerCells{k}"),
                    format!("UMSF54_PlayerRows{k}"),
                ]);
            }
            ["PlayerRows54", ..] => return Err(invalid("Invalid player table row")),
            _ => {}
        }
    }
    let actual = words
        .iter()
        .copied()
        .filter(|s| s.starts_with("UMSF54_Player"))
        .collect::<BTreeSet<_>>();
    if fields != verdicts || actual.into_iter().ne(helpers.iter().map(String::as_str)) {
        return Err(invalid("Unpaired player table receipt"));
    }
    Ok(())
}

#[test]
fn rejects_broken_player_payloads_markers_and_claims() {
    let table = Table {
        parent: "pane",
        width: 6,
        titles: 1,
        worker: 24,
        axis: "p",
        fields: vec!["scores[i0]"],
    };
    let k = binding_key("pane", "Dialog");
    let rows = vec![
        "PlayerRows54\tDialog\tpane\t6\t24\t1\tp\tscores[i0]\t1".to_string(),
        "GraphControl49\tControl\tscores[i0]\tpane\tLabel\tlibNtve_gf_CreateDialogItemLabel\tlibNtve_gf_SetDialogItemText\t-".to_string(),
        "Supported\tDialog\tpane\tDelayed player rows. Test".to_string(),
        "Supported\tControl\tscores[i0]\tProjected stock control. Delayed player column under pane.".to_string(),
    ];
    let mut packed = table.replay();
    packed += &format!(
        r#"
        UMSW_Park(24,1,t,h);
        UMSX_libNtve_gf_CreateDialogItemLabel(pane,1);
        DataTableSetInt(true,"UMS.ordered."+"{k}m0",DialogControlLastCreated());
        UMSX_libNtve_gf_CreateDialogItemLabel(pane,2);
        DataTableSetInt(true,"UMS.ordered."+"{k}m1"+"_"+IntToString(p),DialogControlLastCreated());
        UMSX_libNtve_gf_CreateDialogItemLabel(pane,3);
        scores[p]=DialogControlLastCreated();
        UMSX_libNtve_gf_SetDialogItemText(scores[p],IntToText(p),PlayerGroupAll());"#
    );
    for pass in 0..=3 {
        packed += &format!(
            r#"if(!UMSF54_PlayerRows{k}({pass})){{return UMSF54_OrderIssue({pass},"UMSF54_PlayerRows{k}");}}"#
        );
    }
    let check = |s: &str| verify(&stream(s).unwrap(), &rows);
    check(&packed).unwrap();
    let mut broken = rows.clone();
    broken[1] = broken[1].replace("libNtve_gf_SetDialogItemText", "-");
    assert!(verify(&stream(&packed).unwrap(), &broken).is_err());
    broken[0] = broken[0].replace("scores[i0]\t1", "scores[i0]\t0");
    assert!(verify(&stream(&packed).unwrap(), &broken).is_err());
    verify(
        &stream(&packed.replace("UMSX_libNtve_gf_SetDialogItemText", "NoUpdate")).unwrap(),
        &broken,
    )
    .unwrap();
    for (old, new) in [
        ("UMSX_libNtve_gf_SetDialogItemText", "Ignore"),
        ("scores[p]", "scores[q]"),
        ("IntToString(p)", "IntToString(q)"),
        ("pane,2", "another,2"),
        ("UMSW_Park(24", "UMSW_Park(23"),
        ("Rows54", "Rows55"),
        ("UMSF49_ResolveWindow", "Missing"),
        ("(3))", "(2))"),
    ] {
        assert!(
            check(&packed.replace(old, new)).is_err(),
            "missed corruption of {old}"
        );
    }
    assert!(verify(&stream(&packed).unwrap(), &rows[..2]).is_err());
    assert!(verify(&stream(&packed).unwrap(), &[]).is_err());
}
