//! Pure-Rust OpenCLIP SimpleTokenizer matching `open_clip.tokenizer.SimpleTokenizer`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use regex::Regex;

use crate::engine::{BioClipError, Result};

const START_OF_TEXT: i64 = 49406;
const END_OF_TEXT: i64 = 49407;
pub const CONTEXT_LENGTH: usize = 77;

fn bytes_to_unicode() -> HashMap<u8, char> {
    let mut bs: Vec<u8> = (b'!'..=b'~')
        .chain(0xA1u8..=0xACu8)
        .chain(0xAEu8..=0xFFu8)
        .collect();
    let mut cs: Vec<u32> = bs.iter().map(|&b| b as u32).collect();
    let mut n: u32 = 0;
    for b in 0u8..=255u8 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    bs.into_iter()
        .zip(cs.into_iter().filter_map(char::from_u32))
        .collect()
}

fn get_pairs(word: &[String]) -> HashSet<(String, String)> {
    let mut pairs = HashSet::new();
    for win in word.windows(2) {
        pairs.insert((win[0].clone(), win[1].clone()));
    }
    pairs
}

pub struct ClipTokenizer {
    byte_encoder: HashMap<u8, char>,
    encoder: HashMap<String, i64>,
    bpe_ranks: HashMap<(String, String), usize>,
    pattern: Regex,
}

impl ClipTokenizer {
    pub fn from_files(vocab_path: &Path, merges_path: &Path) -> Result<Self> {
        let vocab_str = fs::read_to_string(vocab_path)
            .map_err(|e| BioClipError::Tokenizer(format!("read vocab.json: {e}")))?;
        let encoder: HashMap<String, i64> = serde_json::from_str(&vocab_str)
            .map_err(|e| BioClipError::Tokenizer(format!("parse vocab.json: {e}")))?;

        let merges_str = fs::read_to_string(merges_path)
            .map_err(|e| BioClipError::Tokenizer(format!("read merges.txt: {e}")))?;
        let mut bpe_ranks = HashMap::new();
        for (rank, line) in merges_str.lines().skip(1).enumerate() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() == 2 {
                bpe_ranks.insert((parts[0].to_string(), parts[1].to_string()), rank);
            }
        }

        // OpenCLIP SimpleTokenizer regex (ASCII/Unicode letters & digits + punctuation)
        let pattern = Regex::new(
            r"(?i)<\|startoftext\|>|<\|endoftext\|>|'s|'t|'re|'ve|'m|'ll|'d|\p{L}+|\p{N}|[^\s\p{L}\p{N}]+",
        )
        .map_err(|e| BioClipError::Tokenizer(format!("regex error: {e}")))?;

        Ok(Self {
            byte_encoder: bytes_to_unicode(),
            encoder,
            bpe_ranks,
            pattern,
        })
    }

    fn bpe(&self, token: &str) -> Vec<String> {
        let chars: Vec<char> = token.chars().collect();
        if chars.is_empty() {
            return Vec::new();
        }
        let mut word: Vec<String> = chars[..chars.len() - 1]
            .iter()
            .map(|c| c.to_string())
            .collect();
        word.push(format!("{}</w>", chars[chars.len() - 1]));

        let mut pairs = get_pairs(&word);
        if pairs.is_empty() {
            return word;
        }

        loop {
            let best = pairs
                .iter()
                .filter_map(|p| self.bpe_ranks.get(p).map(|&r| (r, p.clone())))
                .min_by_key(|(r, _)| *r);
            let Some((_, bigram)) = best else {
                break;
            };
            let (first, second) = bigram;
            let mut new_word = Vec::with_capacity(word.len());
            let mut i = 0;
            while i < word.len() {
                if let Some(j) = word[i..].iter().position(|w| w == &first) {
                    let abs_j = i + j;
                    new_word.extend_from_slice(&word[i..abs_j]);
                    if abs_j + 1 < word.len() && word[abs_j + 1] == second {
                        new_word.push(format!("{first}{second}"));
                        i = abs_j + 2;
                    } else {
                        new_word.push(word[abs_j].clone());
                        i = abs_j + 1;
                    }
                } else {
                    new_word.extend_from_slice(&word[i..]);
                    break;
                }
            }
            word = new_word;
            if word.len() == 1 {
                break;
            }
            pairs = get_pairs(&word);
        }
        word
    }

    /// Encode text into a padded `[CONTEXT_LENGTH]` i64 token array matching OpenCLIP.
    pub fn encode(&self, text: &str) -> [i64; CONTEXT_LENGTH] {
        let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let mut tokens = Vec::with_capacity(CONTEXT_LENGTH);
        tokens.push(START_OF_TEXT);

        for mat in self.pattern.find_iter(&cleaned) {
            let mapped: String = mat
                .as_str()
                .as_bytes()
                .iter()
                .filter_map(|b| self.byte_encoder.get(b).copied())
                .collect();
            for bpe_tok in self.bpe(&mapped) {
                if let Some(&id) = self.encoder.get(&bpe_tok) {
                    tokens.push(id);
                }
            }
        }

        if tokens.len() >= CONTEXT_LENGTH {
            tokens.truncate(CONTEXT_LENGTH);
            tokens[CONTEXT_LENGTH - 1] = END_OF_TEXT;
        } else {
            tokens.push(END_OF_TEXT);
            tokens.resize(CONTEXT_LENGTH, 0);
        }

        let mut out = [0i64; CONTEXT_LENGTH];
        out.copy_from_slice(&tokens[..CONTEXT_LENGTH]);
        out
    }
}
