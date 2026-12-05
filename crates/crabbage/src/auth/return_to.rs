//! The page to open after sign-in: a local path and query, carried through the login in a cookie.

use url::form_urlencoded::{byte_serialize, parse};

/// The longest path and query that is remembered.
const MAX_LENGTH: usize = 2048;

/// Whether `target` is a page of this app that sign-in may return to: a local path that is not
/// protocol-relative, not under `/auth/`, and made of visible ASCII only, so it is a valid
/// `Location` value as it is.
pub(super) fn is_local(target: &str) -> bool {
    target.len() <= MAX_LENGTH
        && target.starts_with('/')
        && !target.starts_with("//")
        && !target.starts_with("/\\")
        && !target.starts_with("/auth/")
        && target.bytes().all(|byte| byte.is_ascii_graphic())
}

/// `target` encoded for a query value or a cookie value.
pub(super) fn encode(target: &str) -> String {
    byte_serialize(target.as_bytes()).collect()
}

/// The target `encoded` carries, if it is a local page.
pub(super) fn decode(encoded: &str) -> Option<String> {
    parse(format!("to={encoded}").as_bytes())
        .next()
        .map(|(_, target)| target.into_owned())
        .filter(|target| is_local(target))
}

#[cfg(test)]
mod tests {
    use super::{decode, encode, is_local};

    #[test]
    fn local_pages_are_accepted() {
        assert!(is_local("/recipes/5?servings=2"));
        assert!(is_local("/plan?week=2026-12-07&day=2026-12-08"));
    }

    #[test]
    fn other_sites_and_sign_in_pages_are_refused() {
        for target in [
            "",
            "recipes",
            "//evil.example/",
            "/\\evil.example",
            "https://evil.example/",
            "/auth/login",
            "/recipes\r\nSet-Cookie: x=y",
            "/recipes with space",
        ] {
            assert!(!is_local(target), "{target:?}");
        }
        assert!(!is_local(&format!("/{}", "a".repeat(2048))));
    }

    #[test]
    fn a_target_survives_encoding() {
        let target = "/recipes?q=lemon%20herb&category=2";
        let encoded = encode(target);
        assert!(
            encoded
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"%*-._+".contains(&byte))
        );
        assert_eq!(decode(&encoded).as_deref(), Some(target));
    }

    #[test]
    fn a_tampered_target_is_dropped() {
        assert_eq!(decode(&encode("//evil.example/")), None);
        assert_eq!(decode("%0d%0a"), None);
    }
}
