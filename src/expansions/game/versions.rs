//! Game version names by protocol number.
//!
//! The server reports its game version name (`server::version()`), which `%server_version%`
//! prefers. This table of protocol numbers verified against a live server is the fallback while
//! that read has not happened or came back empty, and `[server] version_name` overrides both.

/// Protocol number and game version name of verified servers.
///
/// Only add an entry after measuring the protocol number of a real server of that version.
pub const KNOWN_VERSIONS: &[(i32, &str)] = &[(779, "26.4.1")];

/// What `%server_version%` prints when the protocol is not in the table or not known.
pub const UNKNOWN: &str = "unknown";

/// The version name of a protocol number in `table`.
pub fn lookup_in(table: &[(i32, &'static str)], protocol: i32) -> Option<&'static str> {
    table
        .iter()
        .find(|(p, _)| *p == protocol)
        .map(|(_, name)| *name)
}

/// The version name of a protocol number in [`KNOWN_VERSIONS`].
pub fn lookup(protocol: i32) -> Option<&'static str> {
    lookup_in(KNOWN_VERSIONS, protocol)
}

/// The text of `%server_version%`: the override when set, else the table, else `unknown`.
pub fn version_name(
    table: &[(i32, &'static str)],
    protocol: Option<i32>,
    override_name: &str,
) -> String {
    if !override_name.is_empty() {
        return override_name.to_owned();
    }
    protocol
        .and_then(|p| lookup_in(table, p))
        .unwrap_or(UNKNOWN)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[(i32, &str)] = &[(100, "1.0"), (200, "2.0")];

    #[test]
    fn table_lookup() {
        assert_eq!(lookup_in(TABLE, 200), Some("2.0"));
        assert_eq!(lookup_in(TABLE, 1), None);
        assert_eq!(lookup(i32::MIN), None);
    }

    #[test]
    fn override_wins_then_table_then_unknown() {
        assert_eq!(version_name(TABLE, Some(100), "Custom"), "Custom");
        assert_eq!(version_name(TABLE, None, "Custom"), "Custom");
        assert_eq!(version_name(TABLE, Some(100), ""), "1.0");
        assert_eq!(version_name(TABLE, Some(5), ""), "unknown");
        assert_eq!(version_name(TABLE, None, ""), "unknown");
    }

    #[test]
    fn the_shipped_table_has_no_duplicate_protocols() {
        for (i, (p, _)) in KNOWN_VERSIONS.iter().enumerate() {
            assert!(KNOWN_VERSIONS[i + 1..].iter().all(|(q, _)| q != p));
        }
    }
}
