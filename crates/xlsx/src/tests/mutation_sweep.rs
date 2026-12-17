//! A mutation sweep over a workbook that uses most features: every part of the written package is
//! damaged in several ways and the package is read again. Reading may fail or warn, but it must not
//! panic or run away.

use std::io::{Cursor, Read};
use std::time::{Duration, Instant};

use super::make_zip;
use crate::{read_xlsx, write_xlsx};

/// Longest a single read of a damaged package may take.
const MOST: Duration = Duration::from_secs(30);

/// A small deterministic generator, so that a failure repeats.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn parts_of(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..z.len())
        .filter_map(|i| {
            let mut f = z.by_index(i).ok()?;
            if f.is_dir() {
                return None;
            }
            let mut data = Vec::new();
            f.read_to_end(&mut data).ok()?;
            let name = f.name().ok()?.to_string();
            Some((name, data))
        })
        .collect()
}

fn damage(data: &[u8], how: usize, rng: &mut Rng) -> Vec<u8> {
    let mut d = data.to_vec();
    if d.is_empty() {
        return d;
    }
    match how {
        0 => d.truncate(rng.below(d.len())),
        1 => {
            for _ in 0..1 + d.len() / 64 {
                let i = rng.below(d.len());
                d[i] ^= 1 << rng.below(8);
            }
        }
        2 => {
            let a = rng.below(d.len());
            let b = (a + rng.below(64) + 1).min(d.len());
            d.drain(a..b);
        }
        3 => {
            let a = rng.below(d.len());
            let b = (a + rng.below(128) + 1).min(d.len());
            let chunk = d[a..b].to_vec();
            let at = rng.below(d.len());
            d.splice(at..at, chunk);
        }
        4 => {
            // Numbers and quotes are what the readers parse: swap some for others.
            for _ in 0..1 + d.len() / 128 {
                let i = rng.below(d.len());
                d[i] = *b"0123456789-\"<>/&=".get(rng.below(17)).unwrap_or(&b'0');
            }
        }
        _ => {
            let at = rng.below(d.len());
            d.splice(at..at, b"<x a=\"1\"><y>".iter().copied());
        }
    }
    d
}

#[test]
fn damaged_parts_never_panic_or_run_away() {
    let bytes = write_xlsx(&super::roundtrip::sample()).unwrap();
    let parts = parts_of(&bytes);
    assert!(parts.len() > 10, "the sample should use many parts, has {}", parts.len());
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut reads = 0u32;
    for (i, (name, data)) in parts.iter().enumerate() {
        for how in 0..6 {
            for _ in 0..3 {
                let mut set: Vec<(&str, Vec<u8>)> = parts.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
                set[i].1 = damage(data, how, &mut rng);
                let refs: Vec<(&str, &[u8])> = set.iter().map(|(n, d)| (*n, d.as_slice())).collect();
                let zipped = make_zip(&refs);
                let start = Instant::now();
                let _ = read_xlsx(&zipped);
                assert!(start.elapsed() < MOST, "reading {name} damaged by method {how} took {:?}", start.elapsed());
                reads += 1;
            }
        }
    }
    assert!(reads > 100);
}
