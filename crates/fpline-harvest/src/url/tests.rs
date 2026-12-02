use super::*;

fn parameters(value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("value".into(), value.into())])
}

#[test]
fn canonical_endpoints_normalize_only_supported_unreserved_encodings() {
    let url = Url::parse("https://example.test/%61?key=%7e").unwrap();
    assert_eq!(url.text, "https://example.test/a?key=~");
    assert_eq!(url.origin, "https://example.test");
    assert_eq!(url.path_query, "/a?key=~");
    assert_eq!(Url::parse("https://example.test").unwrap().text, "https://example.test/");
    assert_eq!(Url::parse("https://example.test?key=value").unwrap().text, "https://example.test/?key=value");
    let port = Url::parse("https://example.test:8443/path").unwrap();
    assert_eq!(port.robots_url(), "https://example.test:8443/robots.txt");
}

#[test]
fn encoded_delimiters_dot_segments_and_double_encodings_are_refused() {
    for suffix in [
        "/a/../b", "/a/./b", "/a/%2e%2e/b", "/a/%2E/b", "//other/path",
        "/a%2fb", "/a%5Cb", "/a%3fb", "/a%23b", "/a%252fb", "/a%20b",
        "/a%00b", "/a%7fb", "/a%", "/a%0", "/a%GG", "/a\\b", "/a#fragment",
    ] {
        assert!(Url::parse(&format!("https://example.test{suffix}")).is_err(), "{suffix:?}");
    }
}

#[test]
fn unsupported_authorities_and_noncanonical_ports_cannot_alias_endpoints() {
    for url in [
        "HTTPS://example.test/path", "https://EXAMPLE.test/path",
        "https://user@example.test/path", "https://user:pass@example.test/path",
        "https://[::1]/path", "https://exa_mple.test/path", "https://example.test./path",
        "https://example..test/path", "https://-example.test/path",
        "https://example.test:443/path", "http://example.test:80/path",
        "https://example.test:0/path", "https://example.test:0443/path",
        "https://example.test:65536/path", "https://example.test:/path",
        "file://example.test/path", "https://example%2Etest/path",
    ] {
        assert!(Url::parse(url).is_err(), "{url:?}");
    }
}

#[test]
fn raw_pattern_metacharacters_are_refused_while_encoded_literals_remain_canonical() {
    for url in ["https://example.test/file-*.html", "https://example.test/file-$",
        "https://example.test/?value=*", "https://example.test/?value=$"] {
        assert!(Url::parse(url).is_err(), "{url:?}");
    }
    assert_eq!(Url::parse("https://example.test/file-%2a").unwrap().text,
        "https://example.test/file-%2A");
    assert_eq!(Url::parse("https://example.test/file-%24").unwrap().path_query, "/file-%24");
}

#[test]
fn raw_non_uri_ascii_cannot_be_silently_reencoded_by_dispatch() {
    for (raw, encoded) in [
        ('"', "22"), ('<', "3C"), ('>', "3E"), ('^', "5E"),
        ('`', "60"), ('|', "7C"), ('[', "5B"), (']', "5D"),
    ] {
        for suffix in [format!("/file-{raw}"), format!("/?value={raw}")] {
            assert!(Url::parse(&format!("https://example.test{suffix}")).is_err(), "{suffix:?}");
        }
        let canonical = format!("https://example.test/file-%{encoded}?value=%{encoded}");
        assert_eq!(Url::parse(&canonical).unwrap().text, canonical);
    }
}

#[test]
fn template_values_cannot_replace_authority_or_path_query_structure() {
    for value in ["..", ".", "../private", "a/b", "a?b", "a&b", "a=b", "a:b", "a@b",
        "%2e%2e", "a#b", "a\\b", "*", "$", " space"] {
        assert!(expand("https://example.test/{value}?key={value}", &parameters(value)).is_err(), "{value:?}");
    }
    assert!(expand("https://{value}/path", &parameters("other.test")).is_err());
    assert!(expand("{value}://example.test/path", &parameters("https")).is_err());
    let safe = expand("https://example.test/year/{value}?year={value}", &parameters("2025_01-A")).unwrap();
    assert_eq!(safe.text, "https://example.test/year/2025_01-A?year=2025_01-A");
}

#[test]
fn missing_unused_and_malformed_template_parameters_refuse() {
    assert!(expand("https://example.test/{value}", &BTreeMap::new()).is_err());
    assert!(expand("https://example.test/fixed", &parameters("year")).is_err());
    assert!(expand("https://example.test/{value", &parameters("year")).is_err());
    assert!(expand("https://example.test/value}", &BTreeMap::new()).is_err());
    assert!(expand("https://example.test/{value}", &parameters("")).is_err());
    assert!(expand("https://example.test/{value}", &parameters(&"a".repeat(257))).is_err());
    assert!(expand("https://example.test/{value}", &BTreeMap::from([("bad-name".into(), "year".into())])).is_err());
}

#[test]
fn registry_template_origin_stays_fixed_across_parameters() {
    let template = "https://example.test:8443/{year}/data?version={version}";
    assert_eq!(template_origin(template).unwrap(), "https://example.test:8443");
    let first = expand(template, &BTreeMap::from([("year".into(), "2024".into()), ("version".into(), "v1".into())])).unwrap();
    let second = expand(template, &BTreeMap::from([("year".into(), "2025".into()), ("version".into(), "v2".into())])).unwrap();
    assert_eq!(first.origin, second.origin);
    assert_ne!(first.text, second.text);
    assert!(template_origin("https://{host}/path").is_err());
}

#[test]
fn endpoint_and_expansion_bounds_refuse_before_dispatch() {
    let prefix = "https://example.test/";
    let limit = format!("{prefix}{}", "a".repeat(4_096 - prefix.len()));
    assert_eq!(Url::parse(&limit).unwrap().text.len(), 4_096);
    assert!(Url::parse(&format!("{limit}a")).is_err());
    let template = format!("https://example.test{}", "/{value}".repeat(20));
    assert!(expand(&template, &parameters(&"a".repeat(256))).is_err());
}

