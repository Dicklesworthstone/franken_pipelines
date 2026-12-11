//! RFC 9162 §2.1.3.2 and §2.1.4.2. A leaf holds the 32 raw bytes of a
//! blinded commitment. Domain-separated internal nodes hold ordered children.
use fpline_core::hash::sha256_bytes;

type Node = [u8; 32];

fn children(left: Node, right: Node) -> Node {
    let mut data = [0; 65];
    data[0] = 1;
    data[1..33].copy_from_slice(&left);
    data[33..].copy_from_slice(&right);
    sha256_bytes(&data)
}

/// A partially filled right edge can skip levels where no sibling exists.
fn skip_empty_siblings(index: &mut u64, last: &mut u64) {
    while *index != 0 && *index & 1 == 0 {
        *index >>= 1;
        *last >>= 1;
    }
}

pub(super) fn included(commitment: &Node, mut index: u64, size: u64, path: &[Node], root: Node) -> bool {
    if index >= size { return false; }
    let mut leaf = [0; 33];
    leaf[1..].copy_from_slice(commitment);
    let mut sum = sha256_bytes(&leaf);
    let mut last = size - 1;
    for &sibling in path {
        if last == 0 { return false; }
        if index & 1 == 1 || index == last {
            sum = children(sibling, sum);
            skip_empty_siblings(&mut index, &mut last);
        } else {
            sum = children(sum, sibling);
        }
        index >>= 1;
        last >>= 1;
    }
    last == 0 && sum == root
}

pub(super) fn consistent(first: u64, original: Node, size: u64, root: Node, path: &[Node]) -> bool {
    if first >= size { return false; }
    if first == 0 { return path.is_empty() && original == sha256_bytes(b""); }
    let mut index = first - 1;
    let mut last = size - 1;
    while index & 1 == 1 { index >>= 1; last >>= 1; }
    let mut nodes = path.iter().copied();
    let mut old = if first.is_power_of_two() { original }
        else if let Some(seed) = nodes.next() { seed }
        else { return false; };
    let mut new = old;
    for sibling in nodes {
        if last == 0 { return false; }
        if index & 1 == 1 || index == last {
            old = children(sibling, old);
            new = children(sibling, new);
            skip_empty_siblings(&mut index, &mut last);
        } else {
            new = children(new, sibling);
        }
        index >>= 1;
        last >>= 1;
    }
    last == 0 && old == original && new == root
}
