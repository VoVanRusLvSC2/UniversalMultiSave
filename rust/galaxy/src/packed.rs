//! Exact token sequences shared by independent checks on the packed script.
//! Never join raw tokens without delimiters. Two adjacent identifiers may
//! otherwise look like a different function and satisfy an unrelated check.
use crate::delimiters::Delimiters;
pub type Words<'a> = &'a [&'a str];

pub(crate) fn tokens(text: &str) -> Result<Vec<&str>, String> {
    crate::tokens(text)
        .map(|t| t.map(|x| x.text).map_err(|e| e.to_string()))
        .collect()
}
pub(crate) fn positions<'a>(w: Words<'a>, pat: Words<'a>) -> impl Iterator<Item = usize> + 'a {
    w.windows(pat.len().max(1))
        .enumerate()
        .filter_map(move |(i, row)| (row == pat).then_some(i))
}
pub(crate) fn delimiters(words: Words) -> Result<Vec<usize>, String> {
    let mut pairs = vec![0; words.len()];
    let mut stack = Delimiters::default();
    for (i, t) in words.iter().enumerate() {
        if let Some(open) = stack.push(t, 1, i).map_err(|e| e.to_string())? {
            pairs[open] = i;
        }
    }
    stack.finish().map_err(|e| e.to_string())?;
    Ok(pairs)
}

// Constructor discovery starts at a publication and walks back from
// the closing parenthesis. Keep forward-only scans on delimiters().
pub(crate) fn paired_delimiters(words: Words) -> Result<Vec<usize>, String> {
    let mut pairs = delimiters(words)?;
    for i in 0..pairs.len() {
        let close = pairs[i];
        if close > i {
            pairs[close] = i;
        }
    }
    Ok(pairs)
}
