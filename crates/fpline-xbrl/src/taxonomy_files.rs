//! Finds a taxonomy package's documents among a caller's files, by content.
//!
//! A published package is a set of documents that know each other by web
//! address, while its zip unpacks to whatever folders the publisher chose. A
//! reviewed list in `sha256sum` form gives each document's SHA-256 and address,
//! so any folder layout works and no file is trusted for its name. The caller
//! reads the files; this module only matches bytes.
use crate::sha256::sha256_bytes;
use crate::taxonomy::PinnedResource;
use fpline_core::hash::Digest;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The longest list accepted, equal to the loader's default resource limit.
const MAX_DOCUMENTS: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocumentListError {
    Empty,
    TooMany,
    /// This line, counted from 1, is not `<64 hex digits>  <address>`, or
    /// repeats an address.
    Line(usize),
    /// Addresses of listed documents that match none of the files.
    Missing(Vec<String>),
}
impl fmt::Display for DocumentListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the document list is empty"),
            Self::TooMany => write!(f, "the document list is longer than {MAX_DOCUMENTS} lines"),
            Self::Line(line) => write!(
                f,
                "line {line} of the document list is malformed or repeats an address"
            ),
            Self::Missing(uris) => write!(
                f,
                "{} of the package's documents are not among the files, first {}",
                uris.len(),
                uris.first().map_or("", String::as_str)
            ),
        }
    }
}
impl std::error::Error for DocumentListError {}

/// One package's documents: address and expected SHA-256.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentList {
    documents: Vec<(String, [u8; 32])>,
}

impl DocumentList {
    pub fn parse(text: &str) -> Result<Self, DocumentListError> {
        let mut documents = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, line) in text.lines().enumerate() {
            if index == MAX_DOCUMENTS {
                return Err(DocumentListError::TooMany);
            }
            let row = line.split_once("  ").and_then(|(hex, uri)| {
                let digest = Digest::parse_hex(hex).ok()?;
                (!uri.is_empty() && !uri.contains(char::is_whitespace) && seen.insert(uri))
                    .then(|| (uri.to_owned(), *digest.as_bytes()))
            });
            documents.push(row.ok_or(DocumentListError::Line(index + 1))?);
        }
        if documents.is_empty() {
            return Err(DocumentListError::Empty);
        }
        Ok(Self { documents })
    }

    /// Each listed address with its expected SHA-256, in list order.
    pub fn documents(&self) -> impl Iterator<Item = (&str, [u8; 32])> {
        self.documents
            .iter()
            .map(|(uri, sha256)| (uri.as_str(), *sha256))
    }

    /// The listed documents, taken from `files` by SHA-256. Files that are not
    /// listed are ignored. [`crate::taxonomy::TaxonomySet::load`] then checks
    /// the whole list against the package's own pin.
    pub fn find<'a>(
        &'a self,
        files: &'a [Vec<u8>],
    ) -> Result<Vec<PinnedResource<'a>>, DocumentListError> {
        let by_digest: BTreeMap<[u8; 32], &[u8]> = files
            .iter()
            .map(|bytes| (sha256_bytes(bytes), bytes.as_slice()))
            .collect();
        let mut found = Vec::with_capacity(self.documents.len());
        let mut missing = Vec::new();
        for (uri, sha256) in &self.documents {
            match by_digest.get(sha256) {
                Some(&bytes) => found.push(PinnedResource {
                    uri,
                    bytes,
                    sha256: *sha256,
                }),
                None => missing.push(uri.clone()),
            }
        }
        if missing.is_empty() {
            Ok(found)
        } else {
            Err(DocumentListError::Missing(missing))
        }
    }
}
