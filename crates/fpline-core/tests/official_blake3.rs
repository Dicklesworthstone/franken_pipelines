//! Expected answers are the unchanged BLAKE3 1.8.2 upstream fixture.
//! The extractor reads that fixed test-data shape, not untrusted JSON.
use fpline_core::hash::{Digest, Hasher, derive_key, hash, keyed_hash};

const VECTORS: &str = include_str!("../fixtures/blake3/test_vectors.json");
const KEY: &[u8; 32] = b"whats the Elvish word for friend";
const CONTEXT: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";

fn field<'a>(block: &'a str, name: &str) -> &'a str {
    block
        .split_once(&format!("\"{name}\": \""))
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap()
}

#[test]
fn official_blake3_hash_keyed_and_derive_vectors() {
    assert!(VECTORS.contains(CONTEXT));
    assert!(VECTORS.contains(std::str::from_utf8(KEY).unwrap()));
    let mut count = 0;
    for block in VECTORS.split("\"input_len\": ").skip(1) {
        let length: usize = block.split(',').next().unwrap().parse().unwrap();
        let input: Vec<_> = (0..length).map(|index| (index % 251) as u8).collect();
        let expected: Vec<_> = ["hash", "keyed_hash", "derive_key"]
            .into_iter()
            .map(|name| Digest::parse_hex(&field(block, name)[..64]).unwrap())
            .collect();
        assert_eq!(hash(&input), expected[0], "hash length {length}");
        assert_eq!(
            keyed_hash(KEY, &input),
            expected[1],
            "keyed length {length}"
        );
        assert_eq!(
            Digest::from_bytes(derive_key(CONTEXT, &input)),
            expected[2],
            "derive length {length}"
        );
        for (mode, mut stream) in [
            Hasher::new(),
            Hasher::new_keyed(KEY),
            Hasher::new_derive_key(CONTEXT),
        ]
        .into_iter()
        .enumerate()
        {
            for chunk in input.chunks(63) {
                stream.update(chunk);
            }
            assert_eq!(
                stream.finalize(),
                expected[mode],
                "incremental mode {mode}, length {length}"
            );
        }
        count += 1;
    }
    assert_eq!(count, 35, "all published cases must be exercised");
}
