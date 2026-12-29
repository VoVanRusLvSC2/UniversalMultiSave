//! Patch the original action text only where the AST still points to a
//! matching constructor. Recovery counts UTF-16 code units in masked text.
use crate::{positions::Coordinates, templates::render};

pub struct Parent {
    pub owner: String,
    pub size: usize,
    pub spans: Vec<(usize, usize)>,
    pub pause: usize,
}
impl Parent {
    pub fn pin(
        self,
        actions: &str,
        parsed: &str,
        prefix: usize,
        worker: u32,
    ) -> Result<(String, String), String> {
        let offsets = Coordinates::new(actions, parsed);
        let at = |i| {
            offsets
                .byte(i, prefix)
                .ok_or("Shared parent reference changed")
        };
        let pause = at(self.pause)?;
        let mut spans = self.spans;
        spans.sort_unstable();
        let mut result = actions[..pause].to_owned();
        result.push_str("uwHost50=DialogLastCreated();\n");
        let mut pos = pause;
        for (start, stop) in spans {
            let (start, stop) = (at(start)?, at(stop)?);
            if start < pos
                || !actions
                    .get(start..stop)
                    .is_some_and(|s| s.starts_with("DialogLastCreated"))
            {
                return Err("Shared parent reference changed".into());
            }
            result.push_str(&actions[pos..start]);
            result.push_str("uwHost50");
            pos = stop;
        }
        result.push_str(&actions[pos..]);
        let helper = render(
            galaxy!("ParkedParent50"),
            &[
                ("owner", &self.owner),
                ("size", &self.size.to_string()),
                ("worker", &worker.to_string()),
            ],
        );
        Ok((result, helper))
    }
}

pub struct Screen<'a> {
    pub slot: &'a str,
    pub create: &'a str,
    pub initial: &'a str,
    pub fade: &'a str,
    pub original: &'a str,
    pub offsets: [usize; 5],
}
impl Screen<'_> {
    pub fn bind(
        &self,
        actions: &str,
        parsed: &str,
        prefix: usize,
        publish: bool,
    ) -> Option<String> {
        let coordinates = Coordinates::new(actions, parsed);
        let [Some(capture), Some(start), Some(end), Some(first), Some(stop)] =
            self.offsets.map(|i| coordinates.byte(i, prefix))
        else {
            return None;
        };
        if capture > start
            || !actions[..capture].ends_with(';')
            || actions.get(start..end)? != self.original
        {
            return None;
        }
        let branch = render(
            galaxy!("ScreenResume50"),
            &[
                ("slot", self.slot),
                ("create", self.create),
                ("initial", self.initial),
                ("fade", self.fade),
                ("original", self.original),
            ],
        );
        let (before, after, init) = if publish {
            (
                first,
                stop,
                render(
                    galaxy!("ScreenPublish50"),
                    &[
                        ("slot", self.slot),
                        ("initial", self.initial),
                        ("original", actions.get(first..stop)?),
                    ],
                ),
            )
        } else {
            (capture, capture, galaxy!("ScreenCapture50").to_owned())
        };
        Some(format!(
            "{}{}{}{}{}",
            &actions[..before],
            init,
            actions.get(after..start)?,
            branch,
            &actions[end..]
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_coordinates_survive_masked_non_bmp_comment() {
        let text = "/* 😀 */ Wait(1); Attach(DialogLastCreated());";
        let masked = crate::source::mask(text, crate::source::View::Recovery);
        let pos = masked.find("DialogLastCreated").unwrap();
        let parent = |spans| Parent {
            owner: "owner".into(),
            size: 3,
            pause: masked.find("Wait").unwrap(),
            spans,
        };
        let call = (pos, pos + "DialogLastCreated()".len());
        let (edited, helper) = parent(vec![call]).pin(text, &masked, 0, 9).unwrap();
        assert!(edited.starts_with("/* 😀 */ uwHost50="));
        assert!(edited.ends_with("Attach(uwHost50);"));
        assert!(helper.contains("UMSW50_Parent9("));
        assert!(parent(vec![call, call]).pin(text, &masked, 0, 9).is_err());
    }
}
