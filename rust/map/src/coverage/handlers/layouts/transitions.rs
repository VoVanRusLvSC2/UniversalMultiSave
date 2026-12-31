//! Recovery has closed every use of a field over the dependency graph.
//! Reconcile *all* its fade sites with the final map and wait workers before
//! substituting the initial opacity. Never seed an arbitrary numeric handle.
use super::External;
use std::collections::BTreeMap;
use ums_galaxy::{frames::registrations::patch, tokens};
use ums_recovery::Failure;

const SEED: &str =
    include_str!("../../../../../../src/ums_scenario/galaxy/TransparentSeed50.galaxy");

impl External {
    pub(crate) fn bind_transitions(
        &mut self,
        map: &mut String,
        workers: &mut String,
    ) -> Result<(), Failure> {
        if self.transitions.is_empty() {
            return Ok(());
        }
        let mut sites = BTreeMap::<String, Vec<(usize, usize, usize)>>::new();
        for (index, source) in [map.as_str(), workers.as_str()].into_iter().enumerate() {
            let items = tokens(source)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| Failure::InvalidPlan(e.to_string()))?;
            if items.iter().any(|t| t.text == "UMSF50_TransparentId") {
                self.transitions.clear();
                return Ok(());
            }
            for row in items.windows(6) {
                if matches!(
                    row[0].text,
                    "UMSX_Fade" | "UMSX_DialogControlFadeTransparency"
                ) && row[1].text == "("
                    && row[3].text == "."
                    && row[5].text == ","
                {
                    let name = format!("{}.{}", row[2].text, row[4].text);
                    if self.transitions.contains_key(&name) {
                        sites
                            .entry(name)
                            .or_default()
                            .push((index, row[2].start, row[4].end));
                    }
                }
            }
        }
        self.transitions.retain(|name, count| {
            let Some([(axes, _, path)]) = self.rules.get(name).map(Vec::as_slice) else {
                return false;
            };
            axes.is_empty()
                && *count > 0
                && self.verified.0.get(name) == Some(path)
                && !self.verified.1.contains_key(name)
                && sites.get(name).is_some_and(|s| s.len() == *count)
        });
        if self.transitions.is_empty() {
            return Ok(());
        }
        let mut changes = [vec![], vec![]];
        for name in self.transitions.keys() {
            for &(index, start, end) in &sites[name] {
                // Insert around the operand to preserve comments and offsets.
                changes[index].push((start, start, "UMSF50_TransparentId(".into()));
                changes[index].push((end, end, ")".into()));
            }
        }
        let [a, b] = changes;
        *map = patch(map, a).map_err(Failure::InvalidPlan)?;
        *workers = format!(
            "{SEED}\n{}",
            patch(workers, b).map_err(Failure::InvalidPlan)?
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_non_escaping_startup_caption_is_deterministic() {
        use crate::coverage::handlers::{frontend, Analysis, Compiler};
        use ums_recovery::query::Policy;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let hooks = BTreeMap::from([
            (
                "hud.panel".into(),
                ("c_triggerControlTypePanel".into(), "\"HUD/Shell\"".into()),
            ),
            (
                "hud.name".into(),
                (
                    "c_triggerControlTypeLabel".into(),
                    "\"HUD/Shell/Name\"".into(),
                ),
            ),
        ]);
        let label = r#"libNtve_gf_SetDialogItemText(hud.name,StringExternal("Param/Value/Name"),PlayerGroupAll());"#;
        let provider = format!(
            r#"UI hud;
            string SetTitle(){{ {label} return ""; }}
            void Init(){{
                hud.panel=DialogControlHookupStandard(c_triggerControlTypePanel,"HUD/Shell");
                hud.name=DialogControlHookupStandard(c_triggerControlTypeLabel,"HUD/Shell/Name");
                hud.message=SetTitle();
            }}"#
        );
        let empty = "void Extra(){}";
        let result = ast
            .initial_layouts(&[empty.into(), provider.clone()], &hooks)
            .unwrap();
        assert_eq!(
            result.get("hud.name"),
            Some(&Some("\"Param/Value/Name\"".into()))
        );
        assert_eq!(result.get("hud.panel"), Some(&None));
        for change in [
            provider.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
            provider.replace("hud.message=", "Wait(1,1);hud.message="),
            provider.replace("hud.message=", "if(flag)hud.message="),
            provider.replace(label, &format!("{label} {label}")),
            provider.replace("\"Param/Value/Name\"", "dynamicKey"),
            provider.replace("SetTitle(){", "SetTitle(){ if(flag)return \"\";"),
            provider.replace("hud.message=", "Opaque(hud.name);hud.message="),
            provider.replace("hud.message=", "Alias(hud);hud.message="),
        ] {
            assert!(
                !ast.initial_layouts(&[empty.into(), change.clone()], &hooks)
                    .unwrap()
                    .contains_key("hud.name"),
                "{change}"
            );
        }
        let map = r#"void Extra(){ DialogControlSetVisible(hud.panel,PlayerGroupAll(),true); }"#;
        assert!(!ast
            .initial_layouts(&[map.into(), provider], &hooks)
            .unwrap()
            .contains_key("hud.panel"));
    }

    #[test]
    fn recovery_accepts_only_map_owned_fades_and_no_escaping_handle() {
        use crate::coverage::handlers::{frontend, Analysis, Compiler};
        use ums_recovery::query::Policy;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ums_scenario");
        let tools = frontend(&root).unwrap();
        let mut compiler = Compiler::new(&tools).unwrap();
        let mut ast = Analysis {
            frontend: &tools,
            worker: &mut compiler.worker,
            cache: &compiler.cache,
            policy: Policy::Memory,
        };
        let field = "hud.blur";
        let hooks = BTreeMap::from([(
            field.into(),
            ("c_triggerControlTypePanel".into(), "\"HUD/Blur\"".into()),
        )]);
        let provider = r#"UI hud; void Init(){hud.blur=DialogControlHookupStandard(c_triggerControlTypePanel,"HUD/Blur");}"#;
        let action = "DialogControlFadeTransparency(hud.blur,PlayerGroupAll(),1.0,45.0);";
        for (extra, other, valid) in [
            ("", "", true),
            ("Alias(hud);", "", false),
            ("Alias(hud.blur);", "", false),
            ("", action, false),
            ("DialogControlDestroy(hud.blur);", "", false),
        ] {
            let sources = [
                format!("void Play() {{ {action} {extra} }}"),
                format!("{provider} void Extra() {{ {other} }}"),
            ];
            let result = ast.fading_layouts(&sources, &hooks).unwrap();
            assert_eq!(result.get(field).copied(), valid.then_some(1));
            assert!(ast
                .isolated_layouts(&sources, hooks.clone().into_iter().collect())
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn count_both_copies_and_never_partially_instrument_a_family() {
        let mut external = External::default();
        let field = "hud.blur";
        external.rules.insert(
            field.into(),
            vec![(vec![], "c_triggerControlTypePanel".into(), "X".into())],
        );
        external.verified.0.insert(field.into(), "X".into());
        let mut map = "// 💎\nUMSX_Fade(hud /* ok */ .blur,pg,1.0,0.0);".to_owned();
        let mut workers = "UMSX_Fade(hud.blur,pg,0.0,100.0);".to_owned();
        for count in [1, 3, 2] {
            external.transitions.insert(field.into(), count);
            external.bind_transitions(&mut map, &mut workers).unwrap();
            assert_eq!(
                map.contains("UMSF50_TransparentId(hud /* ok */ .blur)"),
                count == 2
            );
            assert_eq!(
                workers.contains("UMSF50_TransparentId(hud.blur)"),
                count == 2
            );
            assert_eq!(external.transitions.contains_key(field), count == 2);
        }
    }
}
