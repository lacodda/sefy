//! What the address stored in a record says: which host it leads to, and
//! whether what is typed there is encrypted on the way.
//!
//! Read from the text alone. Nothing here opens an address, resolves a name or
//! asks anyone anything.

use std::net::{IpAddr, Ipv4Addr};

/// Whether a record's field holds an address of the account it is for: `url`,
/// or one of the further ones an import numbers - `url-2`.
pub(crate) fn is_address_field(name: &str) -> bool {
    match name.strip_prefix("url") {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('-')
            .is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())),
        None => false,
    }
}

/// Whether an address is a web page's.
pub(crate) fn is_web(url: &str) -> bool {
    without_scheme(url, "http").or_else(|| without_scheme(url, "https")).is_some()
}

/// The host behind an address that carries what is typed there unencrypted
/// across a network someone else runs, or `None` when it does not.
///
/// `http://` to this machine or to one on the same network crosses nobody
/// else's: a router, a printer or a server at home rarely has a certificate,
/// and an audit that named them for ever would teach people to skip it.
pub(crate) fn in_the_clear(url: &str) -> Option<String> {
    let host = host(without_scheme(url, "http")?).to_ascii_lowercase();
    let host = host.trim_end_matches('.');
    (!host.is_empty() && !is_nearby(host)).then(|| host.to_owned())
}

/// The host part of an address, as a title would name it:
/// `accounts.example.com` out of
/// `https://www.accounts.example.com:443/sign-in?next=/`.
pub(crate) fn site(url: &str) -> &str {
    let url = url.trim();
    let host = host(url.split_once("://").map_or(url, |(_, rest)| rest));
    host.strip_prefix("www.").unwrap_or(host)
}

/// What follows `scheme://`, whatever case the scheme is written in.
fn without_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    let (written, rest) = url.trim().split_once("://")?;
    written.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// The host in what follows a scheme, without a name before it or a port
/// after it. An IPv6 address comes without its brackets.
fn host(rest: &str) -> &str {
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or("");
    let place = authority.rsplit('@').next().unwrap_or("");
    match place.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => place.split(':').next().unwrap_or(""),
    }
}

/// Whether a host is this machine or one on the same network.
fn is_nearby(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip.to_canonical() {
            IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified() || is_shared(v4)
            }
            IpAddr::V6(v6) => {
                v6.is_loopback() || v6.is_unspecified() || v6.is_unique_local() || v6.is_unicast_link_local()
            }
        };
    }
    // A name with no dot is found only by the network it is on.
    let Some((_, last)) = host.rsplit_once('.') else {
        return true;
    };
    // The endings no public registry gives out, and `.onion`, where the network
    // itself encrypts.
    matches!(last, "localhost" | "local" | "lan" | "internal" | "onion") || host.ends_with(".home.arpa")
}

/// `100.64.0.0/10`, which providers and overlay networks hand out inside their
/// own: like the private ranges, no address of it is reached from outside.
fn is_shared(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    first == 100 && (64..128).contains(&second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_to_a_public_host_is_named_by_its_host() {
        for (url, host) in [
            ("http://forum.example.com", "forum.example.com"),
            ("HTTP://Forum.Example.com:8080/sign-in?next=/", "forum.example.com"),
            ("  http://ada:pass@forum.example.com/a@b ", "forum.example.com"),
            ("http://forum.example.com.", "forum.example.com"),
            ("http://203.0.113.7/", "203.0.113.7"),
            ("http://172.32.0.1", "172.32.0.1"),
            ("http://100.128.0.1", "100.128.0.1"),
            ("http://[2001:db8::7]:8080/", "2001:db8::7"),
            // Looks like a name on the local network, and is not one.
            ("http://localhost.example.com", "localhost.example.com"),
            ("http://192.168.1.1.example.com", "192.168.1.1.example.com"),
        ] {
            assert_eq!(in_the_clear(url).as_deref(), Some(host), "{url}");
        }
    }

    #[test]
    fn this_machine_and_its_network_are_left_alone() {
        for url in [
            "http://localhost:3000",
            "http://app.localhost",
            "http://127.0.0.1:8080/admin",
            "http://10.0.0.1",
            "http://172.16.4.4",
            "http://172.31.255.1",
            "http://192.168.1.1/",
            "http://169.254.10.10",
            "http://100.64.0.9",
            "http://[::1]:8080",
            "http://[fd12:3456::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:192.168.1.1]/",
            "http://router/",
            "http://printer.local",
            "http://nas.lan:5000",
            "http://nas.home.arpa",
            "http://wiki.internal",
        ] {
            assert_eq!(in_the_clear(url), None, "{url}");
        }
    }

    #[test]
    fn what_is_encrypted_or_no_web_address_is_left_alone() {
        for url in [
            "https://forum.example.com",
            "ftp://example.com",
            "forum.example.com",
            "androidapp://com.example",
            "http://",
            "",
        ] {
            assert_eq!(in_the_clear(url), None, "{url}");
        }
    }

    #[test]
    fn an_address_field_is_url_or_a_numbered_one() {
        for name in ["url", "url-2", "url-10"] {
            assert!(is_address_field(name), "{name}");
        }
        for name in ["url-", "url-old", "urls", "site", "login"] {
            assert!(!is_address_field(name), "{name}");
        }
    }

    #[test]
    fn a_site_is_the_host_without_what_surrounds_it() {
        assert_eq!(site("https://www.accounts.example.com:443/sign-in?next=/"), "accounts.example.com");
        assert_eq!(site("example.com/a"), "example.com");
        assert_eq!(site("https://[2001:db8::7]:8443/"), "2001:db8::7");
        assert_eq!(site(""), "");
    }
}
