//! Phase 14 stability harness: deterministic fuzz-style exploration of the public
//! frontend API with truncated, mutated and random sources.
//!
//! Invariants under test:
//! 1. Lexing, parsing, type-checking, diagnostic rendering and IR lowering never panic.
//! 2. Every emitted label stays inside the source text and `start <= end`.
//! 3. If the frontend reports no errors, lowering into verified IR always succeeds.

use std::env;
use std::fs;
use std::path::PathBuf;

use pyzen_diagnostics::render;
use pyzen_ir::lower_source;
use pyzen_sema::check;
use pyzen_source::SourceFile;

/// Deterministic xorshift64* PRNG (no external dependencies).
struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        usize::try_from(self.next_u64() % u64::try_from(n).unwrap_or(1)).unwrap_or(0)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn corpus() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for sub in ["valid", "invalid", "runtime"] {
        let dir = repo_root().join("examples").join(sub);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
                continue;
            }
            let name = format!(
                "fuzz_{sub}_{}",
                path.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("anon.pyzen")
            );
            let text = fs::read_to_string(&path).expect("read corpus example");
            out.push((name, text));
        }
    }
    assert!(!out.is_empty(), "fuzz corpus must not be empty");
    out
}

const ALPHABET: &[char] = &[
    'a', 'z', 'X', '_', '0', '1', '9', ' ', '\t', '\n', '\r', ':', '=', '+', '-', '*', '/', '%',
    '(', ')', '[', ']', '{', '}', ',', '.', '"', '\'', '#', '!', '<', '>', 'é', 'ñ', '€', '😀',
];

fn exercise(name: &str, text: String) {
    let source = SourceFile::new(name.to_owned(), text);
    let out = check(&source);

    for diag in &out.diagnostics {
        for label in diag.labels() {
            let span = label.span();
            assert!(
                span.start() <= span.end(),
                "inverted span {:?} in `{name}`",
                span
            );
            assert!(
                span.end() <= source.text().len(),
                "label span {:?} out of bounds (source is {} bytes) in `{name}`",
                span,
                source.text().len()
            );
        }
        // Rendering must never panic on arbitrary sources.
        let _ = render(diag, &source);
    }

    if !out.has_errors() {
        // A clean frontend must always produce verified IR.
        if let Err(diags) = lower_source(&source) {
            let rendered = diags
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n");
            panic!("clean frontend but IR lowering failed for `{name}`:\n{rendered}");
        }
    }
}

#[test]
fn every_prefix_of_every_corpus_example_is_stable() {
    for (name, text) in corpus() {
        for (idx, _) in text.char_indices() {
            exercise(&format!("{name}_prefix{idx}"), text[..idx].to_owned());
        }
    }
}

#[test]
fn mutated_corpus_examples_are_stable() {
    let corpus = corpus();
    let mut rng = Rng::new(0x5EED_1234_ABCD_0001);
    for (name, text) in &corpus {
        for round in 0..300 {
            let mut chars: Vec<char> = text.chars().collect();
            match rng.below(5) {
                0 if !chars.is_empty() => {
                    let idx = rng.below(chars.len());
                    chars[idx] = ALPHABET[rng.below(ALPHABET.len())];
                }
                1 => {
                    let idx = rng.below(chars.len() + 1);
                    chars.insert(idx, ALPHABET[rng.below(ALPHABET.len())]);
                }
                2 if !chars.is_empty() => {
                    let idx = rng.below(chars.len());
                    let _ = chars.remove(idx);
                }
                3 if !chars.is_empty() => {
                    let start = rng.below(chars.len());
                    let len = rng.below(chars.len() - start).min(64);
                    let slice: Vec<char> = chars[start..start + len].to_vec();
                    let at = rng.below(chars.len() + 1);
                    for (offset, ch) in slice.into_iter().enumerate() {
                        chars.insert(at + offset, ch);
                    }
                }
                _ if !chars.is_empty() => {
                    // Truncate at a random point.
                    let idx = rng.below(chars.len());
                    chars.truncate(idx);
                }
                _ => {}
            }
            let mutated: String = chars.into_iter().collect();
            exercise(&format!("{name}_mut{round}"), mutated);
        }
    }
}

#[test]
fn random_sources_are_stable() {
    let mut rng = Rng::new(0xFACE_B00C_0000_0002);
    for round in 0..2000 {
        let len = rng.below(300);
        let text: String = (0..len)
            .map(|_| ALPHABET[rng.below(ALPHABET.len())])
            .collect();
        exercise(&format!("random{round}"), text);
    }
}
