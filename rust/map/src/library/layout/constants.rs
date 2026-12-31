//! Resolve individual XML frame properties. A scrollable child owns its
//! own state. The provider AST must separately prove script isolation.
use super::{elements, folded, frame_name, Frame, Index};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constant {
    pub kind: String,
    pub layout: String,
    pub caption: Option<String>,
}

fn attrs(n: Frame<'_>, names: &[&str]) -> bool {
    n.attributes()
        .all(|a| names.contains(&a.name()) && !a.value().contains('{'))
}

fn leaf(n: Frame<'_>, name: &str, names: &[&str]) -> bool {
    n.has_tag_name(name) && attrs(n, names) && elements(n).next().is_none()
}

fn anchor(n: Frame<'_>) -> bool {
    leaf(n, "Anchor", &["side", "relative", "pos", "offset"])
}

// Only local Show/Hide controllers with no automatic start or cross-frame
// targets. No script may use this handle after its initial hookup.
fn dormant(n: Frame<'_>) -> bool {
    if !n.has_tag_name("Animation") || !attrs(n, &["name"]) {
        return false;
    }
    let mut event = false;
    for c in elements(n) {
        if !event
            && leaf(c, "Event", &["event", "action"])
            && matches!(c.attribute("event"), Some("Show" | "Hide"))
            && c.attribute("action") == Some("Reset,Play")
        {
            event = true;
        } else if !(c.has_tag_name("Controller")
            && attrs(c, &["type", "end", "side", "relative"])
            && matches!(c.attribute("type"), Some("Anchor" | "Fade" | "Visibility"))
            && c.attribute("end") == Some("Pause")
            && elements(c).all(|key| leaf(key, "Key", &["time", "value", "type", "in", "out"])))
        {
            return false;
        }
    }
    event
}

impl<'a> Index<'a> {
    fn hidden_panel(&self, n: Frame<'a>) -> bool {
        if n.attribute("type") != Some("Frame") || !attrs(n, &["type", "name", "template"]) {
            return false;
        }
        let Some(base) = n
            .attribute("template")
            .and_then(|name| self.unique(name, &self.templates))
        else {
            return false;
        };
        let mut defaults = elements(base);
        let Some(visible) = defaults.next() else {
            return false;
        };
        attrs(base, &["type", "name"])
            && base.attribute("type") == Some("Frame")
            && defaults.next().is_none()
            && leaf(visible, "Visible", &["val"])
            && visible
                .attribute("val")
                .is_some_and(|s| s.eq_ignore_ascii_case("false"))
            && elements(n).all(|c| {
                c.has_tag_name("Frame")
                    || anchor(c)
                    || leaf(c, "Constant", &["name", "val"])
                    || dormant(c)
            })
    }

    pub(super) fn constant_frame(&self, path: &str, kind: &str) -> bool {
        let Some((parent, rest)) = path.split_once('/') else {
            return false;
        };
        let mut current = String::from(parent);
        let mut node: Option<Frame<'a>> = None;
        for part in rest.split('/') {
            if part.is_empty() || !part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return false;
            }
            current.push('/');
            current.push_str(part);
            if self.roots.contains_key(&current) {
                return false;
            }
            let frame = if let Some(ancestor) = node {
                if self.children.contains_key(&current)
                    || (ancestor.attribute("template").is_some() && !self.hidden_panel(ancestor))
                {
                    return false;
                }
                let mut hits = elements(ancestor).filter(|n| {
                    n.has_tag_name("Frame") && frame_name(*n).eq_ignore_ascii_case(part)
                });
                let Some(hit) = hits.next() else { return false };
                if hits.next().is_some() || frame_name(hit) != part {
                    return false;
                }
                hit
            } else {
                let Some(top) = self.unique(&current, &self.roots) else {
                    return false;
                };
                top
            };
            node = Some(frame);
        }
        let Some(node) = node else { return false };
        let name = folded(frame_name(node));
        if self.dynamic_refs.iter().any(|v| v.contains(&name)) {
            return false;
        }
        match kind {
            "c_triggerControlTypePanel" => self.hidden_panel(node),
            "c_triggerControlTypeLabel" => {
                node.attribute("type") == Some("Label")
                    && attrs(node, &["type", "name"])
                    && elements(node).all(|c| {
                        anchor(c)
                            || (leaf(c, "Style", &["val"])
                                && c.attribute("val").is_some_and(|v| {
                                    !v.is_empty()
                                        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                                }))
                    })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::collect_routes;
    use std::collections::BTreeMap;

    const HIDDEN: &str =
        r#"<Desc><Frame name="Invisible" type="Frame"><Visible val="False"/></Frame></Desc>"#;
    const FORM: &str = r#"<Desc><Frame file="GameUI" name="GameUI/HUD">
        <Frame name="Shell" type="Frame" template="Library/Invisible">
            <Animation name="Motion"><Event event="Show" action="Reset,Play"/>
            <Controller type="Fade" end="Pause"><Key type="Curve" time="0" value="0"/></Controller></Animation>
            <Frame name="Body" type="Frame">
                <Anchor relative="$this/Title" side="Bottom" pos="Max"/>
                <Frame type="Label" name="Title"><Style val="Big"/></Frame>
            </Frame>
        </Frame>
    </Frame></Desc>"#;

    fn resolved(base: &str, form: &str) -> Vec<String> {
        let mut hooks = BTreeMap::new();
        let recipes = [
            ("box", "Panel", "Shell"),
            ("title", "Label", "Shell/Body/Title"),
        ]
        .map(|(field, kind, path)| {
            (
                format!("ui.{field}"),
                vec![(
                    false,
                    format!("c_triggerControlType{kind}"),
                    format!("\"HUD/{path}\""),
                )],
            )
        });
        let sources = [("Library".into(), base.into()), ("UI".into(), form.into())];
        collect_routes(recipes.into(), &sources, &mut hooks).unwrap();
        hooks.into_keys().collect()
    }
    #[test]
    fn require_static_descriptor_and_no_cross_frame_writers() {
        assert_eq!(resolved(HIDDEN, FORM), ["ui.box", "ui.title"]);
        for change in [
            FORM.replace("Show", "OnLoad"),
            FORM.replace("type=\"Fade\"", "type=\"Fade\" target=\"Body\""),
            FORM.replace("name=\"Motion\"", "name=\"Motion\" autoPlay=\"true\""),
            FORM.replace(
                "template=\"Library/Invisible\"",
                "template=\"Missing/Invisible\"",
            ),
        ] {
            assert!(resolved(HIDDEN, &change).is_empty());
        }
        assert!(resolved(&HIDDEN.replace("False", "True"), FORM).is_empty());
        for change in [
            FORM.replace("<Style", "<StateGroup/><Style"),
            FORM.replace("<Style", "<Action target=\"Title\"/><Style"),
            FORM.replace("<Style", "<Text val=\"{binding}\"/><Style"),
            FORM.replace(
                "<Frame type=\"Label\"",
                "<Frame type=\"Label\" name=\"Title\"/><Frame type=\"Label\"",
            ),
        ] {
            assert_eq!(resolved(HIDDEN, &change), ["ui.box"]);
        }
    }
}
