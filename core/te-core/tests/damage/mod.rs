//! Damaged copies of good files, for tests of everything that reads a file or a reply. The
//! tests of te-plugin and te-sync include this file by its path.
//!
//! `TE_INVARIANT_ROUNDS` runs more rounds and `TE_INVARIANT_SEED` starts elsewhere.

use std::panic::{AssertUnwindSafe, catch_unwind};

const ROUNDS: u32 = 400;
const SEED: u32 = 0x0da3_a6ed;

/// Xorshift: the same damage on every run.
struct Random(u32);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % below.max(1)
    }

    /// A part of `len` bytes, most often a short one.
    fn part(&mut self, len: usize) -> std::ops::Range<usize> {
        let start = self.next(len + 1);
        let longest = if self.next(4) == 0 { len } else { 8 };
        start..(start + self.next(longest + 1)).min(len)
    }
}

/// What readers tend to trip over, besides the parts of the sample itself.
const PIECES: &[&[u8]] = &[
    b"",
    b"\0",
    b"\n",
    b"\r\n",
    b"\n\n",
    b"\t",
    b" ",
    b"=",
    b"-",
    b"-1",
    b"0",
    b"1",
    b"65536",
    b"4294967295",
    b"18446744073709551615",
    b"99999999999999999999",
    b"#",
    b",",
    b"[",
    b"]",
    b"\"",
    b"\\",
    b"\\u",
    b"..",
    b"/",
    b"\xff",
    b"\xff\xff\xff\xff",
    b"\xe3\x84",
    "\u{feff}".as_bytes(),
    "\u{3000}".as_bytes(),
    "ㄅ".as_bytes(),
    "ˋ".as_bytes(),
    "字".as_bytes(),
    "𠮷".as_bytes(),
    "e\u{301}".as_bytes(),
];

fn damaged(random: &mut Random, sample: &[u8]) -> Vec<u8> {
    let mut bytes = sample.to_vec();
    for _ in 0..=random.next(4) {
        let part = random.part(bytes.len());
        match random.next(7) {
            0 => {
                if let Some(byte) = bytes.get_mut(part.start) {
                    *byte ^= 1 << random.next(8);
                }
            }
            1 => drop(bytes.drain(part)),
            2 => bytes.truncate(part.start),
            3 => {
                let copy = bytes[part].to_vec();
                let at = random.next(bytes.len() + 1);
                bytes.splice(at..at, copy);
            }
            4 => {
                let lines: Vec<&[u8]> = sample.split_inclusive(|&b| b == b'\n').collect();
                let line = lines.get(random.next(lines.len())).copied();
                let at = random.next(bytes.len() + 1);
                bytes.splice(at..at, line.unwrap_or_default().iter().copied());
            }
            5 => {
                let piece = PIECES[random.next(PIECES.len())];
                bytes.splice(part.start..part.start, piece.iter().copied());
            }
            _ => {
                let piece = PIECES[random.next(PIECES.len())];
                bytes.splice(part, piece.iter().copied());
            }
        }
    }
    bytes
}

fn setting(name: &str) -> Option<u32> {
    std::env::var(name).ok()?.parse().ok()
}

/// Runs `check` over each of `samples` and over damaged copies of them. A panic names the round
/// and shows what was read.
pub fn over_damaged(samples: &[&[u8]], check: impl Fn(&[u8])) {
    let first = setting("TE_INVARIANT_SEED").unwrap_or(SEED);
    let run = |seed: u32, bytes: &[u8]| {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| check(bytes))) {
            eprintln!("seed {seed}, read:\n{}", bytes.escape_ascii());
            std::panic::resume_unwind(panic);
        }
    };
    for sample in samples {
        run(0, sample);
    }
    for round in 0..setting("TE_INVARIANT_ROUNDS").unwrap_or(ROUNDS) {
        let seed = first.wrapping_add(round.wrapping_mul(0x9e37_79b9)).max(1);
        let mut random = Random(seed);
        for sample in samples {
            run(seed, &damaged(&mut random, sample));
        }
    }
}

/// [`over_damaged`] for readers of text, which get it with what is not UTF-8 replaced.
pub fn over_damaged_text(samples: &[&str], check: impl Fn(&str)) {
    let samples: Vec<&[u8]> = samples.iter().map(|text| text.as_bytes()).collect();
    over_damaged(&samples, |bytes| check(&String::from_utf8_lossy(bytes)));
}
