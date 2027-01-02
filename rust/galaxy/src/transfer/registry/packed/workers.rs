//! Verify worker-local UI against the packed script, using one function
//! index for every wait family. Never accept a witness from a sibling body.
use super::calls::{endpoints, has, lex, locate};
use std::collections::{HashMap, HashSet};
mod controls;
mod windows;

type Check<T> = Result<T, String>;
pub(super) struct Bodies<'a> {
    words: &'a [&'a str],
    pub(super) ranges: HashMap<&'a str, Option<(usize, usize)>>,
}
impl<'a> Bodies<'a> {
    pub(super) fn new(words: &'a [&'a str], ends: &[usize]) -> Self {
        let mut ranges = HashMap::new();
        for (i, pair) in words.windows(2).enumerate() {
            // A literal roster can be published by an ordinary Galaxy
            // callback without a wait frame. Use the same function types
            // as records::Index and keep duplicate definitions ambiguous.
            if pair[1] != "("
                || !(pair[0].starts_with("UMS")
                    || i > 0 && matches!(words[i - 1], "bool" | "void" | "int"))
            {
                continue;
            }
            let brace = ends[i + 1] + 1;
            if words.get(brace) == Some(&"{") {
                ranges
                    .entry(pair[0])
                    .and_modify(|v| *v = None)
                    .or_insert(Some((brace, ends[brace])));
            }
        }
        Self { words, ranges }
    }
    pub(super) fn get(&self, name: &str) -> Check<&'a [&'a str]> {
        match self.ranges.get(name) {
            Some(Some((l, r))) => Ok(&self.words[*l..*r]),
            Some(None) => Err(format!("Repeated wait function {name}")),
            None => Err(format!("Missing wait function {name}")),
        }
    }
    fn worker(&self, owner: &str) -> Check<&'a [&'a str]> {
        self.get(&format!("UMSW_Run{owner}"))
    }
}
pub(super) fn count(words: &[&str], code: &str) -> Check<usize> {
    let needle = lex(code)?;
    if needle.is_empty() {
        return Err("Empty UI witness".into());
    }
    Ok(words.windows(needle.len()).filter(|w| *w == needle).count())
}
pub(super) fn rows_of<'a, const N: usize>(
    rows: &'a [String],
    tag: &str,
) -> Check<Vec<[&'a str; N]>> {
    rows.iter()
        .filter_map(|row| row.strip_prefix(tag)?.strip_prefix('\t'))
        .map(|row| {
            row.split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| format!("Invalid {tag} row: {row}"))
        })
        .collect()
}
fn action(word: &str) -> &str {
    word.strip_prefix("UMSX_").unwrap_or(word)
}
fn motion(index: &Bodies, rows: &[String]) -> Check<usize> {
    let mut owners = HashSet::new();
    for row in rows
        .iter()
        .filter_map(|r| r.strip_prefix("MotionPanel48\t"))
    {
        let owner = row.split('\t').next().unwrap_or_default();
        if owner.is_empty() || !owners.insert(owner) {
            return Err("Incomplete moving panel frame".into());
        }
        let body = index.worker(owner)?;
        let images = count(body, "uwMotion48Image=UMSL47_DialogControlLastCreated();")?;
        let creates = body
            .windows(4)
            .filter(|w| {
                matches!(
                    action(w[0]),
                    "libNtve_gf_CreateDialogItemImage" | "libNtve_gf_CreateDialogItemLabel"
                ) && w[1..] == ["(", "uwMotion48Panel", ","]
            })
            .count();
        if images < 2
            || images != creates
            || count(
                body,
                "uwMotion48Panel=UMSW48_BeginMotion(UMSL47_DialogCreate(",
            )? != 2
            || count(body, "uwDatamotion1[uwSlot]=uwMotion48Panel;")? != 2
            || count(
                body,
                r#"uwMotion48Generation=UMSL47_Epoch("UMS47.DG."+IntToString(uwMotion48Panel));"#,
            )? != 2
            || count(body, "uwDatamotionepoch1[uwSlot]=uwMotion48Generation;")? != 2
            || !has(body, "uwMotion48Generation=uwDatamotionepoch1[uwSlot];")?
            || count(
                body,
                "UMSW48_ReleaseMotion(uwMotion48Panel,uwMotion48Generation);",
            )? != 1
            || has(body, "DialogLastCreated()")?
        {
            return Err(format!(
                "Moving panel escaped its invocation UMSW_Run{owner}"
            ));
        }
    }
    if !owners.is_empty()
        && (!has(
            index.get("UMSW_Load")?,
            "UMSW48_ReleaseMotion(uwDatamotion1[i],uwDatamotionepoch1[i])",
        )? || !has(
            index.get("UMSW_Fields")?,
            "UMSW48_MotionLive(uwDatamotion1[i],uwDatamotionepoch1[i])",
        )? || !has(index.get("UMSW_Validate")?, r#"UMS_LoadBool(k+"motion1")"#)?)
    {
        return Err("Incomplete moving panel frame".into());
    }
    Ok(owners.len())
}

fn overlays(index: &Bodies, rows: &[String]) -> Check<usize> {
    let entries = rows_of::<2>(rows, "Overlay48")?;
    if entries.is_empty() {
        return Ok(0);
    }
    for (name, required) in [
        ("UMSW_Save", "UMSW48_SaveOverlays()"),
        ("UMSW_Load", "UMSW48_LoadOverlays()"),
        ("UMSW_Validate", "UMSW48_CheckOverlays()"),
        ("UMSW48_SaveOverlays", "UMSX_Control(row,id,true)"),
        ("UMSW48_LoadOverlays", "UMSX_Control(row,id,false)"),
        (
            "UMSW48_CreateImage",
            "UMSL47_RegisterControl(UMSX_libNtve_gf_CreateDialogItemImage(panel,",
        ),
        ("UMSW48_CreatePanel", "UMSL47_DialogCreate("),
    ] {
        if !has(index.get(name)?, required)? {
            return Err(format!("Missing overlay path {name}"));
        }
    }
    let mut seen = HashSet::new();
    let codec = index.get("UMSW_Fields")?;
    for [owner, slot] in entries {
        if !seen.insert(owner) {
            return Err("Duplicate wait overlay owner".into());
        }
        let body = index.worker(owner)?;
        if !has(body, &format!("uwOverlay48=UMSW48_NewOverlay({owner});"))?
            || !has(body, "UMSW48_AddImage(uwOverlay48,")?
            || !has(body, &format!("uwOverlay48=uwData{slot}[uwSlot];"))?
            || !has(body, &format!("uwData{slot}[uwSlot]=uwOverlay48;"))?
            || !has(codec, &format!("UMS_SaveInt(k,uwData{slot}[i]);"))?
            || !has(codec, &format!("uwData{slot}[i]=UMS_LoadInt(k);"))?
            || !has(
                index.get("UMSW_Validate")?,
                &format!(r#"owner=={owner}&&!UMSW48_ValidOverlayRef(k+"{slot}",owner)"#),
            )?
        {
            return Err(format!("Incomplete overlay binding {owner}"));
        }
    }
    Ok(seen.len())
}

pub type Totals = (usize, usize, usize, usize);
pub fn verify(words: &[&str], rows: &[String], mode: &str) -> Check<Totals> {
    let index = Bodies::new(words, &endpoints(words)?);
    let mut totals = Totals::default();
    match mode {
        "all" => {
            totals = (
                windows::verify(&index, rows)?,
                motion(&index, rows)?,
                overlays(&index, rows)?,
                controls::verify(&index, rows)?,
            )
        }
        "windows" => totals.0 = windows::verify(&index, rows)?,
        "motion" => totals.1 = motion(&index, rows)?,
        "overlays" => totals.2 = overlays(&index, rows)?,
        "controls" => totals.3 = controls::verify(&index, rows)?,
        "variants" => controls::variants(&index, rows)?,
        _ => return Err(format!("Invalid wait UI mode {mode}")),
    }
    Ok(totals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_callback_is_not_a_prototype_or_another_worker() {
        let src =
            "bool Build(bool run); void Other(){Build(true);} bool Build(bool run){return run;}";
        let words = lex(src).unwrap();
        let index = Bodies::new(&words, &endpoints(&words).unwrap());
        assert_eq!(index.get("Build").unwrap(), ["{", "return", "run", ";"]);
        assert!(index.get("if").is_err());
        assert!(index.worker("Build").is_err());
        let duplicate = format!("{src} void Build(){{}}");
        let repeated = lex(&duplicate).unwrap();
        assert!(Bodies::new(&repeated, &endpoints(&repeated).unwrap())
            .get("Build")
            .is_err());
    }

    #[test]
    fn exact_worker_and_identifiers() {
        let src = r#"void UMSW_Run8(){btn=uwDatacontrol1[uwSlot];}
            void UMSW_Fields(){UMS_SaveString(k,UMSW_Key(uwDatacontrol1[i]));uwDatacontrol1[i]=UMSW_Button(UMS_LoadString(k));}"#;
        let rows = ["WaitControl48\t8\tfn\tbtn\tuwDatacontrol1".into()];
        let run = |s: &str| verify(&lex(s).unwrap(), &rows, "all");
        assert_eq!(run(src), Ok((0, 0, 0, 1)));
        for source in [
            src.replace("btn=", "otherbtn="),
            src.replace(
                "btn=uwDatacontrol1[uwSlot];",
                r#"log("btn=uwDatacontrol1[uwSlot];");"#,
            ),
            src.replace("UMSW_Run8", "UMSW_Run80"),
            src.replace("UMS_SaveString", "OtherUMS_SaveString"),
            src.replace("UMSW_Button", "UMSW_Changed"),
            format!("{src} void UMSW_Run8(){{}}"),
        ] {
            assert!(run(&source).is_err());
        }
    }
}
