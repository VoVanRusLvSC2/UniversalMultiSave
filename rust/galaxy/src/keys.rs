//! UMS12 stores the first eight SHA-256 bytes of the exact UTF-8 expression.
//! Changing case, whitespace or separators would silently orphan existing fields.
use sha2::{Digest, Sha256};

pub fn fingerprint(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    format!(
        "{:016x}",
        u64::from_be_bytes(digest[..8].try_into().unwrap())
    )
}

pub fn binding_key(path: &str, kind: &str) -> String {
    format!("A{}", fingerprint(&format!("{path}{kind}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefix_and_order() {
        assert_eq!(binding_key("ab", "c"), "Aba7816bf8f01cfea");
        assert_eq!(fingerprint(""), "e3b0c44298fc1c14");
    }
}
