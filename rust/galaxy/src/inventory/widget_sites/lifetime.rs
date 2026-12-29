//! Decide if an integer field can be restored without an engine handle.
//! An included file may publish the trigger, invalidate the sentinel or
//! shadow a destructor. Check the entire translation unit before binding.
use super::{Names, Routes};
use std::collections::HashMap;

#[derive(Default)]
pub struct Candidates {
    pub dormant: Vec<(String, String, String, String)>,
    pub unused: Names,
    pub globals: Names,
    pub readers: Vec<(String, Vec<String>)>,
    pub vacant: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Handles {
    pub dormant: HashMap<String, (String, String)>,
    pub unused: Names,
    pub readers: HashMap<String, Vec<String>>,
    pub vacant: Routes,
}

fn external(name: &str, others: &[String]) -> bool {
    others.iter().any(|other| other.contains(name))
}
fn root(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap()
}

impl Candidates {
    pub fn classify(self, includes: &Names, others: &[String]) -> Handles {
        let mut out = Handles::default();
        if others.is_empty() {
            for (key, kind, wrapper, _) in self.dormant {
                if !key.starts_with("libA55E0401_") {
                    out.dormant.insert(key, (kind, wrapper));
                }
            }
        }
        // A shared trigger can invoke an otherwise private callback.
        if self.globals.is_disjoint(includes) {
            out.unused = self
                .unused
                .into_iter()
                .filter(|name| !external(name, others))
                .collect();
        }
        if !includes.contains("c_invalidDialogControlId") {
            for (path, readers) in self.readers {
                if !includes.contains(&path)
                    && readers
                        .iter()
                        .all(|name| !includes.contains(name) && !external(name, others))
                {
                    out.readers.insert(path, readers);
                }
            }
        }
        for (path, kind) in self.vacant {
            let base = root(&path);
            if (base.starts_with("gv_") || base.starts_with("lib") && base.contains("_gv_"))
                && !base.starts_with("libA55E0401_")
                && !external(base, others)
            {
                out.vacant.insert(path, kind);
            }
        }
        out
    }
}

/// A reference to the containing record or array can modify a member
/// without ever mentioning the path of that member.
pub fn private_vacant(candidates: Vec<(String, String)>, others: &[String]) -> Routes {
    candidates
        .into_iter()
        .filter(|(path, _)| !external(root(path), others))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Candidates {
        Candidates {
            dormant: vec![("gv_d".into(), "Dialog".into(), "open".into(), "run".into())],
            unused: Names::from(["show".into()]),
            globals: Names::from(["gt_start".into()]),
            readers: vec![("gv_a".into(), vec!["read".into()])],
            vacant: vec![("lib2_gv_arr[].button".into(), "Control".into())],
        }
    }
    #[test]
    fn sentinel_only_in_one_file() {
        let local = example().classify(&Names::new(), &[]);
        assert_eq!(local.dormant["gv_d"].1, "open");
        assert!(local.unused.contains("show"));
        assert_eq!(local.readers["gv_a"], ["read"]);
        assert_eq!(local.vacant["lib2_gv_arr[].button"], "Control");
        let shared = example().classify(
            &Names::from(["gt_start".into()]),
            &["read(lib2_gv_arr[4]);".into()],
        );
        assert!(shared.dormant.is_empty() && shared.unused.is_empty());
        assert!(shared.readers.is_empty() && shared.vacant.is_empty());
    }
    #[test]
    fn record_reference_is_enough_to_escape() {
        assert!(private_vacant(example().vacant, &["consume(lib2_gv_arr);".into()]).is_empty());
    }
}
