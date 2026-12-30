//! Keep Python conversion types separate from the native compiler.
pub type RewindResult = (String, String, Vec<String>, Vec<String>, Vec<String>);
pub type ClockResult = (
    String,
    String,
    String,
    Vec<(usize, usize, Option<String>)>,
    String,
    std::collections::BTreeMap<String, String>,
);
