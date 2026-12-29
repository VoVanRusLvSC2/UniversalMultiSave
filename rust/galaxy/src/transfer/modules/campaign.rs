//! Only instrument generated worker calls. Bind the optional rate codec to
//! our own wave template so an identical statement in map code is untouched.
use crate::{calls::Syntax, source::ScalarText, templates::sections};

pub fn used(source: &str) -> Result<bool, String> {
    if !source.contains("AI") {
        return Ok(false);
    }
    let syntax = Syntax::parse(source)?;
    let campaign = syntax.calls("AI").any(|c| {
        matches!(
            c.name,
            "AICampaignStart" | "AISetDifficulty" | "AISetAPM" | "AIAttackWaveSend" | "AIWaveSend"
        ) && !declaration(&syntax, c.index, c.after)
    });
    Ok(campaign)
}

fn declaration(syntax: &Syntax, index: usize, after: usize) -> bool {
    syntax.items.get(after).is_some_and(|t| t.text == "{")
        || index > 0 && syntax.items[index - 1].text == "void"
}

pub fn options() -> String {
    format!("{}{}", galaxy!("AIOptions"), galaxy!("AIWaves"))
}

pub fn workers(runtime: &str, adapter: &str) -> Result<(String, String, usize), String> {
    let waves = galaxy!("AIWaves");
    let unchanged = || (runtime.to_owned(), adapter.to_owned(), 0);
    if runtime.is_empty() || !adapter.contains(waves) {
        return Ok(unchanged());
    }
    let syntax = Syntax::parse(runtime)?;
    let source = ScalarText::new(runtime);
    let mut output = String::from(galaxy!("AIHooks"));
    let mut start = 0;
    let mut count = 0;
    for site in syntax.calls("AI") {
        let target = match (site.name, site.spans.len()) {
            ("AISetAPM", 2) => "UMSA_Rate",
            ("AICampaignStart", 1) => "UMSA_Start",
            _ => continue,
        };
        if declaration(&syntax, site.index, site.after) {
            continue;
        }
        let name = &syntax.items[site.index];
        output.push_str(source.slice(start, name.start));
        output.push_str(target);
        start = name.end;
        count += 1;
    }
    if count == 0 {
        return Ok(unchanged());
    }
    output.push_str(&runtime[source.byte(start)..]);
    let rates = sections(galaxy!("AIRates"));
    let mut bound = waves.to_owned();
    for stage in ["capture", "restore"] {
        let anchor = rates[stage];
        if bound.matches(anchor).count() != 1 {
            return Err(format!("ambiguous AI {stage} hook"));
        }
        bound = bound.replacen(anchor, rates[&*format!("{stage}_rates")], 1);
    }
    Ok((output, adapter.replacen(waves, &bound, 1), count))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn instrument_calls_only_and_scope_substitutions_to_the_wave_template() {
        let preface = "void AISetAPM(int player,int rate);\n// AISetAPM(0,0)\n";
        let src=format!("{preface}void F(){{ string a=\"Союзник AICampaignStart(2)\"; AICampaignStart /*x*/ (1); AISetAPM(Next(),Rate(4,5)); }}");
        let extra = "                    matched+=1;\n";
        let (worker, adapter, n) = workers(&src, &format!("{extra}{}{extra}", options())).unwrap();
        assert_eq!(n, 2);
        assert!(worker.contains(preface));
        assert!(worker.contains("Союзник AICampaignStart(2)"));
        assert!(worker.contains("UMSA_Start /*x*/ (1); UMSA_Rate(Next(),Rate(4,5));"));
        assert_eq!(adapter.matches("uaRateKnown[p]=false;").count(), 1);
        assert!(adapter.starts_with(&format!("{extra}{}", galaxy!("AIOptions"))));
        assert!(adapter.ends_with(extra));
        assert!(!used(preface).unwrap());
        assert!(used(&src).unwrap());
    }
}
