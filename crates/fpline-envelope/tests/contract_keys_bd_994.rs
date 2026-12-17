#![forbid(unsafe_code)]

use fpline_envelope::IdempotencyKey;

#[test]
fn contract_keys_parse_and_bind_the_documented_subjects() {
    let withdrawal = include_str!("../../fpline-authz/CONTRACT.md")
        .lines()
        .find(|line| line.starts_with("fpline effect withdraw ") && line.contains("--key fpline1:"))
        .unwrap();
    let args: Vec<_> = withdrawal.split_whitespace().collect();
    let key = IdempotencyKey::parse(args[7]).unwrap();
    assert_eq!(key.to_string(), args[7]);
    assert_eq!(key.world().to_string(), "sim.w7kq2ma.3e81c0d9");
    assert_eq!(
        (key.family(), key.scope(), key.subject()),
        ("withdraw", "SYS-A", args[3])
    );
    assert_eq!((key.time_coordinate(), key.generation()), ("NT", 0));

    let rss = include_str!("../../fpline-cli/CONTRACT.md")
        .split('`')
        .find(|s| s.contains(":raw:ecollection:") && s.starts_with("fpline1:"))
        .unwrap();
    let key = IdempotencyKey::parse(rss).unwrap();
    assert_eq!(key.to_string(), rss);
    assert_eq!(key.world().to_string(), "sho.deplocal.1");
    assert_eq!((key.family(), key.scope()), ("raw", "ecollection"));
    let (sha, time) = key.subject().split_once('.').unwrap();
    assert_eq!(sha.len(), 64);
    assert!(sha.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(time, "1796256000");
    assert_eq!((key.time_coordinate(), key.generation()), ("NT", 0));
    for bad in [
        args[7].replace("sim.w7kq2ma.3e81c0d9", "WORLD"),
        rss.replace("sho.deplocal.1", "$WORLD"),
    ] {
        assert!(IdempotencyKey::parse(&bad).is_err());
    }
}
