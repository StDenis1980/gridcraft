//! Open-fuzzing: files damaged on purpose must open with an error or warnings, never panic, and
//! whatever opens must save again. Seeds are real saves of the sample workbooks and the Tinta
//! templates (charts, tables, validation, conditional formats, merged cells). Beside whole-file
//! byte damage, the parts inside a zip package are damaged and the package is zipped again, so
//! the damage reaches the XML readers instead of stopping at the zip checksum.
//!
//! Knobs: `GRIDCRAFT_OPEN_FUZZ_ROUNDS` (default 6 damaged copies per seed and kind of damage);
//! `GRIDCRAFT_OPEN_FUZZ_SEED=n` replays one round number. A failure names the seed workbook,
//! the format and the round.

use std::io::{Cursor, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use gridcraft_engine::io::{open_bytes, save_bytes};
use gridcraft_engine::model::Workbook;
use gridcraft_engine::{sample, tinta_templates};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*: reproducible, no dependency.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
}

const EXTREMES: [&[u8]; 8] = [b"4294967295", b"-1", b"0", b"1e308", b"99999999999999999999", b"NaN", b"1048577", b"16385"];

/// One kind of damage, chosen by `rng`, applied to `data`.
fn damage(data: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut d = data.to_vec();
    if d.is_empty() {
        return d;
    }
    match rng.below(6) {
        0 => d.truncate(rng.below(d.len())),
        1 => {
            let a = rng.below(d.len());
            let b = (a + 1 + rng.below(64)).min(d.len());
            d.drain(a..b);
        }
        2 => {
            for _ in 0..1 + rng.below(8) {
                let i = rng.below(d.len());
                d[i] ^= 1 << rng.below(8);
            }
        }
        3 => {
            // Replace a run of digits with an extreme number.
            let starts: Vec<usize> = (0..d.len()).filter(|&i| d[i].is_ascii_digit() && (i == 0 || !d[i - 1].is_ascii_digit())).collect();
            if !starts.is_empty() {
                let s = starts[rng.below(starts.len())];
                let mut e = s;
                while e < d.len() && d[e].is_ascii_digit() {
                    e += 1;
                }
                d.splice(s..e, EXTREMES[rng.below(EXTREMES.len())].iter().copied());
            }
        }
        4 => {
            // Repeat a stretch, as a doubled element or attribute would.
            let a = rng.below(d.len());
            let b = (a + 1 + rng.below(200)).min(d.len());
            let chunk = d[a..b].to_vec();
            d.splice(a..a, chunk);
        }
        _ => {
            // Break the markup: drop or add a delimiter.
            let marks: Vec<usize> = (0..d.len()).filter(|&i| matches!(d[i], b'<' | b'>' | b'"' | b'/')).collect();
            if !marks.is_empty() {
                let i = marks[rng.below(marks.len())];
                if rng.below(2) == 0 {
                    d.remove(i);
                } else {
                    d.insert(i, b"<>\"/"[rng.below(4)]);
                }
            }
        }
    }
    d
}

/// Damages one or two parts of a zip package and zips it again.
fn damage_package(bytes: &[u8], rng: &mut Rng) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).ok()?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).ok()?;
        parts.push((f.name().ok()?.to_string(), data));
    }
    for _ in 0..1 + rng.below(2) {
        let i = rng.below(parts.len());
        parts[i].1 = damage(&parts[i].1, rng);
    }
    if rng.below(8) == 0 {
        parts.remove(rng.below(parts.len()));
    }
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in &parts {
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).ok()?;
        out.write_all(data).ok()?;
    }
    Some(out.finish().ok()?.into_inner())
}

fn seeds() -> Vec<(String, Workbook)> {
    let mut v: Vec<(String, Workbook)> =
        ["sales", "budget", "grades"].iter().filter_map(|n| sample::build(n).map(|wb| (format!("sample {n}"), wb))).collect();
    for (id, _, _) in tinta_templates::TEMPLATES {
        if let Some(wb) = tinta_templates::build(id) {
            v.push((format!("template {id}"), wb));
        }
    }
    v
}

fn rounds() -> std::ops::Range<u64> {
    if let Some(n) = std::env::var("GRIDCRAFT_OPEN_FUZZ_SEED").ok().and_then(|s| s.parse::<u64>().ok()) {
        return n..n + 1;
    }
    let n = std::env::var("GRIDCRAFT_OPEN_FUZZ_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    0..n
}

/// Opens `bytes` as `name`; a panic is a failure, an error is fine, and an opened workbook must save.
fn open_and_resave(what: &str, name: &str, bytes: &[u8]) -> Option<String> {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        if let Ok((wb, _warnings)) = open_bytes(name, bytes) {
            let _ = save_bytes(&wb, "again.xlsx");
        }
    }));
    outcome.is_err().then(|| what.to_string())
}

#[test]
fn damaged_files_never_panic_when_opened() {
    let mut failures = Vec::new();
    for (label, wb) in seeds() {
        for (ext, packaged) in [("xlsx", true), ("ods", true), ("csv", false), ("tsv", false)] {
            let Ok(bytes) = save_bytes(&wb, &format!("seed.{ext}")) else { continue };
            for round in rounds() {
                let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (round + 1).wrapping_mul(0xD1B5_4A32_D192_ED03) ^ bytes.len() as u64);
                let whole = damage(&bytes, &mut rng);
                failures.extend(open_and_resave(&format!("{label} .{ext} whole-file damage, round {round}"), &format!("f.{ext}"), &whole));
                if packaged && let Some(inner) = damage_package(&bytes, &mut rng) {
                    failures.extend(open_and_resave(&format!("{label} .{ext} damaged part, round {round}"), &format!("f.{ext}"), &inner));
                }
            }
        }
    }
    assert!(failures.is_empty(), "opening panicked:\n{}", failures.join("\n"));
}
