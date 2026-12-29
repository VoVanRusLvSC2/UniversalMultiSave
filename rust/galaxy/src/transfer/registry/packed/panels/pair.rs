//! A scalar host and one element of a dialog array publish the same handle.
//! Confirm both transfer paths, not just the presence of a factory helper.
use super::{once, Check, Passes};
use crate::{keys::binding_key, transfer::owners::indexed};

fn projection(block: &[&str], path: &str, key: &str, save: bool, isolated: bool) -> Check<usize> {
    let raw = format!("k={key};UMSL_Widget(k,{path},{path},false,{save});");
    if isolated && super::super::workers::count(block, &raw)? == 1 {
        return once(block, &raw);
    }
    once(block,&format!("k={key}; if(UMSL47_Owns(k,false,{path})){{ UMSL47_Widget(k,{path},false,{save}); }}else{{ UMSL47_Widget(k,0,false,{save}); }}"))
}
pub(super) fn linked(
    passes: &Passes<'_>,
    body: &[&str],
    host: &str,
    cell: &str,
    begin: usize,
    end: usize,
) -> Check<()> {
    let key = binding_key(host, "Dialog");
    let (base, idx) = cell
        .strip_suffix(']')
        .and_then(|s| s.split_once('['))
        .ok_or("Malformed panel alias")?;
    if idx.is_empty() || !idx.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Nonliteral panel alias".into());
    }
    let alias = format!("{base}[i0]");
    let literal = binding_key(cell, "Dialog");
    let direct = super::super::workers::count(body, &format!("string peer=\"{literal}\";"))? == 1;
    let (peer, peer_key) = if direct {
        (cell, format!("\"{literal}\""))
    } else {
        let family = binding_key(&alias, "Dialog");
        once(body, &format!("string peer=\"{family}_{idx}\";"))?;
        (alias.as_str(), indexed(&alias, "Dialog", &["i0".into()]))
    };
    once(body, &format!("string key=\"{key}\";"))?;
    once(body, &format!("{host}=UMSL47_Claim(key,false,windowId);"))?;
    once(body, &format!("{cell}=UMSL47_Claim(peer,false,windowId);"))?;
    once(body,&format!("if ({host}!=windowId || {cell}!=windowId || !UMSL47_Owns(key,false,windowId) || !UMSL47_Owns(peer,false,windowId)) {{ UMSL47_DialogDestroy(windowId); return false; }}"))?;
    for (block, save) in [(&passes.save, true), (&passes.prepare, false)] {
        let primary = projection(block, host, &format!("\"{key}\""), save, true)?;
        let secondary = projection(block, peer, &peer_key, save, false)?;
        if !save && (primary <= begin || secondary <= begin || primary >= end || secondary >= end) {
            return Err(format!("Late panel projection {host}"));
        }
    }
    Ok(())
}
