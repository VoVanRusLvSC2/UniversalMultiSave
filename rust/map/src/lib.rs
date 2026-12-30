//! Map metadata, validated component trees and recovery archives.
pub mod anchors;
pub mod archive;
pub mod basic;
pub mod build;
pub mod cache;
pub mod catalog_targets;
pub mod cli;
pub mod components;
pub mod coverage;
pub mod dependencies;
pub mod doodads;
pub mod embed;
pub mod evidence;
pub mod export;
pub mod gui;
pub mod layout_report;
pub mod library;
mod linkage;
pub mod map_info;
pub mod mods;
pub mod pack;
pub mod project;
pub mod publication;
pub mod publish;
pub mod recovery;
pub mod references;
pub mod report_diff;
pub mod retention;
pub mod script;
pub mod sectors;
pub mod sources;
pub mod startup;
pub mod tree;
pub mod user_fields;
pub mod wizard;
mod xml;

/// Preload the same literal filenames as the Galaxy runtime. Escape zero
/// first so that an underscore can never collide with a literal "0X".
pub fn bank_names(id: &str) -> Option<Vec<String>> {
    if !(1..=48).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    let base = format!("UMS12{}", id.replace('0', "00").replace('_', "0X"));
    let mut names = Vec::with_capacity(64);
    for part in 0..32 {
        let suffix = if part == 0 {
            String::new()
        } else {
            part.to_string()
        };
        for side in ['A', 'B'] {
            names.push(format!("{base}{side}{suffix}"));
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    #[test]
    fn preloads() {
        let names = super::bank_names("A_0").unwrap();
        assert_eq!(names.len(), 64);
        assert_eq!(names[0], "UMS12A0X00A");
        assert_eq!(names[63], "UMS12A0X00B31");
        assert_ne!(names, super::bank_names("A0X0").unwrap());
        for id in ["", "a.b", "a/b", "\u{0430}", &"a".repeat(49)] {
            assert!(super::bank_names(id).is_none());
        }
    }
}
