//! Insert the runtime only after scenario analysis, so its own actions can
//! never be mistaken for actions performed by the author.
use crate::components::{index, invalid, relative};
use crate::xml::{self, read, write};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;
use ums_galaxy::tokens;
use unicode_casefold::UnicodeCaseFold;

const LIB: &str = "A55E0401";
const LAYOUT: &str = "Base.SC2Data/UI/Layout/UMS.SC2Layout";

pub fn library(data: &str) -> io::Result<String> {
    let doc = xml::parse(data, "Runtime Triggers")?;
    let mut libs = doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("Library") && n.attribute("Id") == Some(LIB));
    let lib = libs
        .next()
        .ok_or_else(|| invalid("Incomplete UMS distribution."))?;
    if libs.next().is_some() {
        return Err(invalid("Duplicate UMS library"));
    }
    let mut result = xml::serialize(lib, "")?;
    if let Some(tail) = lib.next_sibling().filter(|n| n.is_text()) {
        result.push_str(&xml::escape(tail.text().unwrap_or_default()));
    }
    Ok(result)
}

fn triggers(source: &str, lib: &str) -> io::Result<String> {
    let doc = xml::parse(source, "Triggers")?;
    let root = doc.root_element();
    if !root.has_tag_name("TriggerData")
        || root
            .children()
            .any(|n| n.has_tag_name("Library") && n.attribute("Id") == Some(LIB))
    {
        return Err(invalid(
            "Expected editable TriggerData without an embedded UMS library.",
        ));
    }
    let fragment = format!("\n    {lib}");
    // '<' and '>' may also occur inside a quoted attribute.
    let mut quote = None;
    let mut out = String::new();
    for (i, c) in source[root.range()].char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c == '>' {
            let at = root.range().start + i + 1;
            if source[..at].ends_with("/>") {
                out = xml::insert(source, root, &fragment)?;
            } else {
                out.push_str(&source[..at]);
                out.push_str(&fragment);
                out.push_str(&source[at..]);
            }
            break;
        }
    }
    xml::parse(&out, "Embedded Triggers")?;
    Ok(out)
}

fn script(source: &str) -> io::Result<String> {
    // Look up an actual include token. A commented example must not shadow
    // the directive that the runtime already supplies.
    let mut parts = tokens(source);
    while let Some(t) = parts.next() {
        let t = t.map_err(|e| invalid(e.to_string()))?;
        if !t.text.eq_ignore_ascii_case("include") {
            continue;
        }
        let Some(next) = parts.next() else {
            break;
        };
        let next = next.map_err(|e| invalid(e.to_string()))?;
        if t.line != next.line || !next.text.eq_ignore_ascii_case("\"TriggerLibs/NativeLib\"") {
            continue;
        }
        let start = source
            .split_inclusive('\n')
            .take(t.line - 1)
            .map(str::len)
            .sum::<usize>();
        let line = source[start..].split('\n').next().unwrap_or_default();
        if line
            .trim_start()
            .strip_prefix(t.text)
            .is_some_and(|tail| tail.trim() == next.text)
        {
            let mut out = source.to_owned();
            out.replace_range(start..start + line.len(), "");
            return Ok(out);
        }
    }
    Ok(source.to_owned())
}

fn locales(folder: &Path) -> io::Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for dir in fs::read_dir(folder)? {
        let path = dir?.path();
        if !path.is_dir() {
            continue;
        }
        let name = relative(folder, &path)?;
        if let Some((id, ext)) = name.rsplit_once('.') {
            if id.chars().count() == 4
                && ext.eq_ignore_ascii_case("SC2Data")
                && !id.eq_ignore_ascii_case("base")
            {
                result.insert(name);
            }
        }
    }
    Ok(result)
}

fn existing(file: &Path) -> io::Result<String> {
    if file.try_exists()? {
        read(file)
    } else {
        Ok(String::new())
    }
}

fn localize(folder: &Path, runtime: &Path) -> io::Result<()> {
    let components = folder.join("ComponentList.SC2Components");
    let source = read(&components)?;
    let doc = xml::parse(&source, "ComponentList")?;
    let declared: BTreeSet<_> = doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("DataComponent") && n.attribute("Type") == Some("text"))
        .filter_map(|n| n.attribute("Locale"))
        .collect();
    let local = locales(folder)?;
    let mut languages = local.clone();
    let mut seen: BTreeSet<String> = local.iter().map(|s| s.case_fold().collect()).collect();
    for lang in locales(runtime)? {
        if seen.insert(lang.case_fold().collect()) {
            languages.insert(lang);
        }
    }
    let mut fallback = folder.join("enUS.SC2Data/LocalizedData");
    if !fallback.is_dir() {
        if let Some(first) = local.first() {
            fallback = folder.join(first).join("LocalizedData");
        }
    }
    // Clone author strings before any runtime keys are appended.
    if fallback.is_dir() {
        let files = index(&fallback)?;
        for lang in languages.difference(&local) {
            for file in files.values() {
                let dest = folder
                    .join(lang)
                    .join("LocalizedData")
                    .join(relative(&fallback, file)?);
                fs::create_dir_all(dest.parent().unwrap())?;
                fs::copy(file, dest)?;
            }
        }
    }
    let mut add = String::new();
    for lang in languages {
        let dest = folder.join(&lang).join("LocalizedData");
        let mut src = runtime.join(&lang).join("LocalizedData");
        if !src.is_dir() {
            src = runtime.join("enUS.SC2Data/LocalizedData");
        }
        fs::create_dir_all(&dest)?;
        let name = lang.split_once('.').unwrap().0;
        if !declared.contains(name) {
            add.push_str(&format!(
                "<DataComponent Type=\"text\" Locale=\"{}\">GameText</DataComponent>",
                xml::escape(name)
            ));
        }
        let version = folder.join(&lang).join("GameText.version");
        let from = src.with_file_name("GameText.version");
        if !version.try_exists()? && from.is_file() {
            fs::copy(from, version)?;
        }
        let trigger = dest.join("TriggerStrings.txt");
        write(
            &trigger,
            &format!(
                "\u{feff}{}\nTrigger/Name/AB260000=UMS - Start\n{}",
                existing(&trigger)?,
                read(&src.join("TriggerStrings.txt"))?
            ),
        )?;
        let game = dest.join("GameStrings.txt");
        let ui = read(&src.join("GameStrings.txt"))?
            .lines()
            .filter(|s| s.starts_with("UI/UMS42/"))
            .collect::<Vec<_>>()
            .join("\n");
        write(&game, &format!("\u{feff}{}\n{ui}\n", existing(&game)?))?;
    }
    fs::write(
        components,
        format!(
            "{}{}",
            xml::HEADER,
            xml::serialize(doc.root_element(), &add)?
        ),
    )
}

fn merge(file: &Path, tag: &str, content: &str) -> io::Result<()> {
    let text = if file.try_exists()? {
        read(file)?
    } else {
        format!("<{tag}></{tag}>")
    };
    let label = file.to_string_lossy();
    let doc = xml::parse(&text, &label)?;
    let root = doc.root_element();
    if !root.has_tag_name(tag) {
        return Err(invalid(format!("Cannot merge {label}")));
    }
    let result = xml::insert(&text, root, &format!("\n{content}\n"))?;
    xml::parse(&result, &label)?;
    fs::create_dir_all(file.parent().unwrap())?;
    write(file, &result)
}

pub fn install(folder: &Path, runtime: &Path, lib: &str) -> io::Result<()> {
    let layout = folder.join(LAYOUT);
    if layout.try_exists()? {
        return Err(invalid("Existing UMS layout."));
    }
    let path = folder.join("Triggers");
    write(&path, &triggers(&read(&path)?, lib)?)?;
    let galaxy = folder.join("MapScript.galaxy");
    let body = read(&runtime.join("Base.SC2Data/LibA55E0401.galaxy"))?;
    write(&galaxy, &format!("{body}\n{}", script(&read(&galaxy)?)?))?;
    localize(folder, runtime)?;
    fs::create_dir_all(layout.parent().unwrap())?;
    fs::copy(runtime.join(LAYOUT), &layout)?;
    merge(
        &layout.with_file_name("DescIndex.SC2Layout"),
        "Desc",
        r#"<Include path="UI/Layout/UMS.SC2Layout"/>"#,
    )?;
    let light = "Base.SC2Data/GameData/LightData.xml";
    let data = read(&runtime.join(light))?;
    let extra = data
        .split_once("<Catalog>")
        .and_then(|(_, s)| s.split_once("</Catalog>"))
        .ok_or_else(|| invalid("Missing runtime light catalog"))?
        .0;
    merge(&folder.join(light), "Catalog", extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_include_is_consumed() {
        let example = "/*\ninclude \"TriggerLibs/NativeLib\"\n*/\n";
        let live = "  include \"TriggerLibs/NativeLib\"\n";
        assert_eq!(
            script(&format!("{example}{live}int x;")).unwrap(),
            format!("{example}\nint x;")
        );
        assert_eq!(script(example).unwrap(), example);
    }
    #[test]
    fn splice_preserves_authored_xml() {
        let xml = r#"<!-- <TriggerData> --><TriggerData name="a>b"><Root /></TriggerData>"#;
        let lib = r#"<Library Id="A55E0401" />"#;
        let embedded = triggers(xml, lib).unwrap();
        assert_eq!(
            embedded,
            xml.replace("<Root />", &format!("\n    {lib}<Root />"))
        );
        assert!(triggers(&embedded, lib).is_err());
    }
}
