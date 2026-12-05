//! Completed-file reconciliation and repair.
//!
//! A completed capture file is described by a manifest: one vetted digest
//! per fixed-size chunk plus a digest of the whole file. Digests are
//! computed with vetted SHA-256 (`sha2`, `crate::sha256_digest` by default)
//! and passed in through a `DigestFn`; this module never hashes anything itself. The receiver verifies each chunk against the
//! manifest, records exactly which chunks are missing or corrupt, and the
//! repair plan is the coalesced list of missing ranges to re-fetch over
//! HTTPS. A file is complete only when every chunk verifies and the total
//! digest matches; a partial file is never presented as complete.

use crate::DigestFn;

pub const DEFAULT_CHUNK_SIZE: usize = 65_536;
pub const MIN_CHUNK_SIZE: usize = 1024;
pub const MAX_CHUNK_SIZE: usize = 1_048_576;
/// At 64 KiB chunks this caps a single file at 256 MiB of digests.
pub const MAX_CHUNKS: usize = 4096;

/// Manifest for one completed capture file. `chunk_digests[i]` is the
/// vetted digest of chunk `i`; `total_digest` is the vetted digest of the
/// whole file bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileManifest {
    pub file_id: String,
    pub byte_length: u64,
    pub chunk_size: u32,
    pub chunk_digests: Vec<[u8; 32]>,
    pub total_digest: [u8; 32],
}

impl FileManifest {
    /// Build a manifest from complete file bytes. The caller supplies the
    /// vetted hash function; chunking is fixed-size with a short last chunk.
    pub fn build(
        file_id: String,
        data: &[u8],
        chunk_size: usize,
        hasher: &DigestFn,
    ) -> Result<Self, String> {
        if file_id.trim().is_empty() || file_id.len() > 256 {
            return Err("file id must be 1..256 bytes".into());
        }
        if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size) {
            return Err("chunk size must be 1 KiB..1 MiB".into());
        }
        let chunk_count = data.len().div_ceil(chunk_size);
        if chunk_count > MAX_CHUNKS {
            return Err("file needs more than 4096 chunks".into());
        }
        let mut chunk_digests = Vec::with_capacity(chunk_count);
        let mut offset = 0;
        while offset < data.len() {
            let end = (offset + chunk_size).min(data.len());
            chunk_digests.push(hasher(&data[offset..end]));
            offset = end;
        }
        Ok(Self {
            file_id,
            byte_length: data.len() as u64,
            chunk_size: chunk_size as u32,
            chunk_digests,
            total_digest: hasher(data),
        })
    }

    pub fn chunk_count(&self) -> usize {
        self.chunk_digests.len()
    }

    /// Expected length of chunk `index`: full size except the last chunk.
    pub fn expected_chunk_len(&self, index: usize) -> Option<usize> {
        if index >= self.chunk_digests.len() {
            return None;
        }
        let remaining = self.byte_length as usize - index * self.chunk_size as usize;
        Some(remaining.min(self.chunk_size as usize))
    }

    /// Verify one chunk against the manifest. `Ok(false)` is a digest or
    /// length mismatch (corrupt chunk, not an error); `Err` is a bad index.
    pub fn verify_chunk(
        &self,
        index: usize,
        bytes: &[u8],
        hasher: &DigestFn,
    ) -> Result<bool, String> {
        let Some(expected_len) = self.expected_chunk_len(index) else {
            return Err("chunk index out of range".into());
        };
        if bytes.len() != expected_len {
            return Ok(false);
        }
        Ok(hasher(bytes) == self.chunk_digests[index])
    }

    /// Verify whole-file bytes against the total digest.
    pub fn verify_total(&self, data: &[u8], hasher: &DigestFn) -> bool {
        data.len() as u64 == self.byte_length && hasher(data) == self.total_digest
    }
}

/// Receiver-side reconciliation state for one file: which chunks have
/// verified, how many bytes are in, and what is still missing.
#[derive(Clone, Debug)]
pub struct Reconciler {
    manifest: FileManifest,
    received: Vec<bool>,
    received_bytes: u64,
}

impl Reconciler {
    pub fn new(manifest: FileManifest) -> Self {
        let count = manifest.chunk_count();
        Self {
            manifest,
            received: vec![false; count],
            received_bytes: 0,
        }
    }

    pub fn manifest(&self) -> &FileManifest {
        &self.manifest
    }

    /// Accept one chunk after verification. Returns `Ok(true)` when the
    /// chunk verified (a duplicate of an already-received chunk also
    /// returns true but is not counted twice) and `Ok(false)` when it did
    /// not verify and was not stored. `Err` is a bad index.
    pub fn receive_chunk(
        &mut self,
        index: usize,
        bytes: &[u8],
        hasher: &DigestFn,
    ) -> Result<bool, String> {
        if index >= self.received.len() {
            return Err("chunk index out of range".into());
        }
        if !self.manifest.verify_chunk(index, bytes, hasher)? {
            return Ok(false);
        }
        if !self.received[index] {
            self.received[index] = true;
            self.received_bytes += bytes.len() as u64;
        }
        Ok(true)
    }

    /// Indexes of chunks not yet received, ascending.
    pub fn missing_chunks(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.received.len() {
            if !self.received[i] {
                out.push(i as u32);
            }
            i += 1;
        }
        out
    }

    /// Repair plan: missing chunks coalesced into inclusive ranges
    /// `(first, last)` for re-fetch. Empty when the file is complete.
    pub fn missing_ranges(&self) -> Vec<(u32, u32)> {
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let mut i = 0;
        while i < self.received.len() {
            if !self.received[i] {
                let start = i as u32;
                let mut end = start;
                while i + 1 < self.received.len() && !self.received[i + 1] {
                    i += 1;
                    end = i as u32;
                }
                ranges.push((start, end));
            }
            i += 1;
        }
        ranges
    }

    pub fn is_complete(&self) -> bool {
        self.received.iter().all(|r| *r)
    }

    pub fn received_bytes(&self) -> u64 {
        self.received_bytes
    }

    /// Fraction received, 0.0..1.0. An empty file counts as complete (1.0).
    pub fn progress_fraction(&self) -> f64 {
        if self.manifest.byte_length == 0 {
            1.0
        } else {
            self.received_bytes as f64 / self.manifest.byte_length as f64
        }
    }
}
