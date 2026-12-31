//! Resolve hook paths across a complete set of UI descriptors. XML alone
//! can propose an immutable frame. Recovery still has to rule out script writes.
use super::{folded, invalid, key, xml, MAX_SCRIPT};
use roxmltree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

mod constants;
pub use constants::Constant;
pub type Constants = BTreeMap<String, Constant>;

pub type Source = (String, String); // file stem and descriptor body
pub type Hooks = Vec<(String, Vec<(bool, String, String)>)>;
pub type Candidates = Vec<(String, (String, String))>;
pub type Routes = (BTreeMap<String, String>, Candidates);
pub(super) const LIMIT: usize = 256;

pub type Verified = (BTreeMap<String, String>, BTreeMap<String, (String, String)>);
pub type Sources = Vec<(String, (String, String))>;

pub fn external(
    ast: &mut ums_recovery::analysis::Analysis<'_>,
    reader: &super::reader::Reader<'_>,
    roots: &[std::path::PathBuf],
    hooks: Hooks,
    code: String,
    providers: Sources,
) -> Result<Verified, ums_recovery::Failure> {
    resolve(ast, reader, roots, hooks, code, providers, false).map(|p| p.0)
}

pub type Transitions = BTreeMap<String, usize>;
pub(crate) fn resolve(
    ast: &mut ums_recovery::analysis::Analysis<'_>,
    reader: &super::reader::Reader<'_>,
    roots: &[std::path::PathBuf],
    hooks: Hooks,
    code: String,
    providers: Sources,
    transitions: bool,
) -> Result<(Verified, Transitions, Constants), ums_recovery::Failure> {
    use ums_recovery::Failure;
    let docs = reader
        .descriptors(roots)
        .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut constants = Constants::new();
    let mut initialized = BTreeMap::new();
    let (transparent, candidates) = collect_routes(hooks, &docs, &mut initialized)
        .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
    let mut passive = BTreeMap::new();
    let mut fades = BTreeMap::new();
    if !providers.is_empty() && (!candidates.is_empty() || !initialized.is_empty()) {
        let mut names = HashSet::new();
        let mut scripts = vec![code];
        for (name, (header, body)) in providers {
            if !names.insert(name) {
                return Err(Failure::InvalidPlan("Duplicate library provider".into()));
            }
            scripts.extend([header, body]);
        }
        // Unresolved includes could change an otherwise isolated template.
        if super::closure::passive_imports(&scripts, &names).map_err(Failure::InvalidPlan)? {
            if transitions {
                let eligible = candidates
                    .iter()
                    .filter(|(k, (_, path))| transparent.get(k) == Some(path))
                    .cloned()
                    .collect();
                fades = ast.fading_layouts(&scripts, &eligible)?;
            }
            passive = ast.isolated_layouts(&scripts, candidates)?;
            if transitions {
                initialized
                    .retain(|name, _| !passive.contains_key(name) && !fades.contains_key(name));
                for (field, caption) in ast.initial_layouts(&scripts, &initialized)? {
                    let (kind, layout) = initialized[&field].clone();
                    constants.insert(
                        field,
                        Constant {
                            kind,
                            layout,
                            caption,
                        },
                    );
                }
            }
        }
    }
    Ok(((transparent, passive), fades, constants))
}

pub fn members(index: &str) -> io::Result<Vec<Source>> {
    let doc = xml::parse(index, "UI descriptor index")?;
    let mut result = vec![];
    for include in doc.root_element().children().filter(Node::is_element) {
        let path = include.attribute("path").unwrap_or("").replace('\\', "/");
        key(&path)?;
        let file = path.rsplit('/').next().unwrap();
        let Some((stem, ext)) = file.rsplit_once('.') else {
            return Err(invalid("Invalid UI descriptor name"));
        };
        if !include.has_tag_name("Include")
            || stem.is_empty()
            || !ext.eq_ignore_ascii_case("sc2layout")
            || result.len() >= LIMIT
        {
            return Err(invalid("Invalid UI descriptor entry"));
        }
        result.push((
            stem.into(),
            format!("Base.SC2Data\\{}", path.replace('/', "\\")),
        ));
    }
    Ok(result)
}

type Frame<'a> = Node<'a, 'a>;
type Frames<'a> = HashMap<String, Vec<Frame<'a>>>;
#[derive(Default)]
struct Index<'a> {
    roots: Frames<'a>,
    children: Frames<'a>,
    templates: Frames<'a>,
    refs: HashSet<String>,
    dynamic_refs: HashSet<String>,
    props: HashSet<String>,
}

fn frame_name(node: Frame<'_>) -> &str {
    node.attribute("name").unwrap_or("")
}
fn elements(node: Frame<'_>) -> impl Iterator<Item = Frame<'_>> {
    node.children().filter(Node::is_element)
}
fn allowed(name: &str) -> bool {
    matches!(
        name,
        "Anchor"
            | "RenderType"
            | "BlurAmount"
            | "Alpha"
            | "Texture"
            | "TextureType"
            | "Tiled"
            | "Width"
            | "Height"
    )
}
// A numeric colour literal is baked into the descriptor. Styles, constants
// and bindings can change independently of the handle and need another proof.
fn fixed_property(node: Frame<'_>) -> bool {
    allowed(node.tag_name().name())
        || (node.has_tag_name("Color")
            && node.attributes().len() == 1
            && node.attribute("val").is_some_and(|s| {
                !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok()
            }))
}

impl<'a> Index<'a> {
    fn add(&mut self, stem: &str, root: Frame<'a>) -> io::Result<()> {
        if !root.has_tag_name("Desc") {
            return Err(invalid("Expected a UI descriptor"));
        }
        for node in root.descendants().filter(Node::is_element) {
            if node.tag_name().namespace().is_some() || node.has_tag_name("Include") {
                return Err(invalid("Incomplete UI descriptor closure"));
            }
            for attr in node.attributes() {
                if !node.has_tag_name("Frame") {
                    self.props.insert(attr.value().to_owned());
                }
                if !node.has_tag_name("Frame") || attr.name() != "name" {
                    self.refs.insert(folded(attr.value()));
                    // An anchor can read a sibling's dimensions but cannot
                    // change that sibling's flags or write its caption.
                    if !(node.has_tag_name("Anchor") && attr.name() == "relative") {
                        self.dynamic_refs.insert(folded(attr.value()));
                    }
                }
            }
        }
        for frame in elements(root).filter(|n| n.has_tag_name("Frame")) {
            let name = frame_name(frame);
            match frame.attribute("file").unwrap_or("") {
                "GameUI" if name.starts_with("GameUI/") => {
                    let parent = &name[7..];
                    self.roots.entry(parent.to_owned()).or_default().push(frame);
                    for child in elements(frame).filter(|n| n.has_tag_name("Frame")) {
                        let path = format!("{parent}/{}", frame_name(child));
                        self.children.entry(path).or_default().push(child);
                    }
                }
                "" => self
                    .templates
                    .entry(format!("{stem}/{name}"))
                    .or_default()
                    .push(frame),
                _ => {}
            }
        }
        Ok(())
    }

    fn unique(&self, path: &str, other: &Frames<'a>) -> Option<Frame<'a>> {
        let mut items = self
            .children
            .get(path)
            .into_iter()
            .chain(other.get(path))
            .flatten();
        let first = *items.next()?;
        items.next().is_none().then_some(first)
    }

    // Only zero is unambiguous across the different engine alpha scales.
    fn transparent(&self, mut frame: Frame<'a>) -> bool {
        let mut seen = HashSet::new();
        let mut zero = None;
        while seen.insert(frame) {
            let mut found = false;
            for child in elements(frame) {
                if !allowed(child.tag_name().name()) || elements(child).next().is_some() {
                    return false;
                }
                if child.has_tag_name("Alpha") {
                    if found {
                        return false;
                    }
                    found = true;
                    zero.get_or_insert(child.attribute("val") == Some("0"));
                }
            }
            let base = frame.attribute("template").unwrap_or("");
            if base.is_empty() {
                return zero == Some(true);
            }
            let Some([node]) = self.templates.get(base).map(Vec::as_slice) else {
                return false;
            };
            frame = *node;
        }
        false
    }

    // Cache the subtree height, not just success. Reuse through a deeper
    // template chain must still respect the engine-independent depth limit.
    fn height(
        &self,
        node: Frame<'a>,
        depth: u8,
        cache: &mut HashMap<Frame<'a>, Option<u8>>,
    ) -> Option<u8> {
        if depth > 16 {
            return None;
        }
        if let Some(&answer) = cache.get(&node) {
            return answer.filter(|h| h + depth <= 16);
        }
        cache.insert(node, None);
        let mut height = 0;
        if let Some(base) = node.attribute("template").filter(|s| !s.is_empty()) {
            height = self.height(self.unique(base, &self.templates)?, depth + 1, cache)? + 1;
        }
        for child in elements(node) {
            let name = child.tag_name().name();
            if name == "Frame" {
                height = height.max(self.height(child, depth + 1, cache)? + 1);
            } else if !(fixed_property(child)
                || matches!(name, "MinVisibleAspectRatio" | "MaxVisibleAspectRatio"))
                || elements(child).next().is_some()
            {
                return None;
            }
        }
        cache.insert(node, Some(height));
        Some(height)
    }
}

pub fn routes(hooks: Hooks, sources: &[Source]) -> io::Result<Routes> {
    collect_routes(hooks, sources, &mut BTreeMap::new())
}

fn collect_routes(
    hooks: Hooks,
    sources: &[Source],
    initialized: &mut BTreeMap<String, (String, String)>,
) -> io::Result<Routes> {
    if sources.len() > LIMIT
        || sources
            .iter()
            .map(|(_, text)| text.len() as u64)
            .sum::<u64>()
            > MAX_SCRIPT
    {
        return Err(invalid("UI descriptor set exceeds analysis limit"));
    }
    let documents = sources
        .iter()
        .map(|(stem, text)| xml::parse(text, stem))
        .collect::<io::Result<Vec<_>>>()?;
    let mut index = Index::default();
    for ((stem, _), doc) in sources.iter().zip(&documents) {
        index.add(stem, doc.root_element())?;
    }
    let mut transparent = BTreeMap::new();
    let mut passive = vec![];
    for (field, recipes) in hooks {
        let [(false, kind, literal)] = recipes.as_slice() else {
            continue;
        };
        if field.matches('.').count() == 1
            && matches!(
                kind.as_str(),
                "c_triggerControlTypePanel" | "c_triggerControlTypeLabel"
            )
            && index.constant_frame(literal.trim_matches('"'), kind)
        {
            initialized.insert(field.clone(), (kind.clone(), literal.clone()));
        }
        if !matches!(
            kind.as_str(),
            "c_triggerControlTypePanel" | "c_triggerControlTypeImage"
        ) {
            continue;
        }
        let path = literal.trim_matches('"');
        let leaf = path.rsplit('/').next().unwrap();
        if leaf.is_empty() {
            continue;
        }
        if let Some(node) = index.unique(path, &index.roots) {
            if !index.props.iter().any(|v| v.contains(leaf)) && index.transparent(node) {
                transparent.insert(field.clone(), literal.clone());
            }
        }
        let leaf = folded(leaf);
        if field.matches('.').count() != 1 || index.refs.iter().any(|v| v.contains(&leaf)) {
            continue;
        }
        if let Some(node) = index.unique(path, &index.templates) {
            if index.height(node, 0, &mut HashMap::new()).is_some() {
                passive.push((field, (kind.clone(), literal.clone())));
            }
        }
    }
    Ok((transparent, passive))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn proof(base: &str, extra: &str) -> Routes {
        let hooks = vec![(
            "ui.icon".into(),
            vec![(
                false,
                "c_triggerControlTypeImage".into(),
                "\"HUD/Icon\"".into(),
            )],
        )];
        let sources = [
            ("Base".into(), format!("<Desc>{base}</Desc>")),
            (
                "Game".into(),
                format!(
                    r#"<Desc><Frame file="GameUI" name="GameUI/HUD"><Frame name="Icon" template="Base/Fade"/></Frame>{extra}</Desc>"#
                ),
            ),
        ];
        routes(hooks, &sources).unwrap()
    }
    #[test]
    fn actual_template_ancestry_and_sibling_writes() {
        let base = r#"<Frame name="Fade"><Alpha val="0"/></Frame>"#;
        let (alpha, possible) = proof(base, "");
        assert_eq!(alpha["ui.icon"], "\"HUD/Icon\"");
        assert_eq!(possible.len(), 1);
        assert_eq!(
            proof(base, r#"<Animation target="HUD/Icon"/>"#),
            Routes::default()
        );
        assert_eq!(
            proof(
                r#"<Frame name="Fade" template="Base/Fade"><Alpha val="0"/></Frame>"#,
                ""
            ),
            Routes::default()
        );
        assert_eq!(
            proof(
                r#"<Frame name="Fade"><Alpha val="0"><Condition/></Alpha></Frame>"#,
                ""
            ),
            Routes::default()
        );
    }
    #[test]
    fn static_colour_is_not_a_style_or_an_opacity_proof() {
        let frame = |value: &str| {
            proof(
                &format!(r#"<Frame name="Fade"><Color {value}/><Alpha val="0"/></Frame>"#),
                "",
            )
        };
        let (alpha, passive) = frame(r#"val="0""#);
        assert!(alpha.is_empty());
        assert_eq!(passive.len(), 1);
        for invalid in [
            r#"val="$Style""#,
            r#"val="0" player="1""#,
            r#"val="4294967296""#,
        ] {
            assert!(frame(invalid).1.is_empty());
        }
    }

    #[test]
    fn path_and_document_limits() {
        assert_eq!(
            members(r#"<Desc><Include path="UI\Kit.SC2Layout"/></Desc>"#).unwrap(),
            [("Kit".into(), "Base.SC2Data\\UI\\Kit.SC2Layout".into())]
        );
        assert!(members(r#"<Desc><Include path="../Kit.SC2Layout"/></Desc>"#).is_err());
        assert!(routes(vec![], &[("Kit".into(), "<Desc><Include/></Desc>".into())]).is_err());
        assert!(routes(vec![], &vec![("a".into(), "<Desc/>".into()); 257]).is_err());
    }
}
