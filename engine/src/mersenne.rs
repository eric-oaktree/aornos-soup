//! The dice that maps, weather and the museum are made with, which came from 0.1. They can't be shared between threads, so creatures use `Dice` instead.
use crate::chance::Chance;
use crate::maths::{cos, ln, sin, TAU};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};

const N: usize = 624;

/// The Mersenne Twister, by Makoto Matsumoto and Takuji Nishimura.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(u32, Vec<u32>, Option<f64>)", into = "(u32, Vec<u32>, Option<f64>)")]
pub struct Mersenne {
    state: Vec<u32>,
    at: usize,
    /// `gauss` makes two at a time.
    spare: Option<f64>,
}

impl From<(u32, Vec<u32>, Option<f64>)> for Mersenne {
    fn from((_, mut state, spare): (u32, Vec<u32>, Option<f64>)) -> Self {
        let at = state.pop().unwrap_or(0) as usize;
        Mersenne { state, at, spare }
    }
}

impl From<Mersenne> for (u32, Vec<u32>, Option<f64>) {
    /// The first number is always 3. It is left from 0.1, and saves have it.
    fn from(mut m: Mersenne) -> Self {
        m.state.push(m.at as u32);
        (3, m.state, m.spare)
    }
}

impl Mersenne {
    pub fn new(seed: u64) -> Self {
        let key = [seed as u32, (seed >> 32) as u32];
        Self::from_key(if key[1] == 0 { &key[..1] } else { &key })
    }

    /// Seeded with text.
    pub fn from_text(text: &str) -> Self {
        // The text and its digest, read as one big number, lowest word first.
        let bytes = [text.as_bytes(), Sha512::digest(text).as_slice()].concat();
        let word = |four: &[u8]| four.iter().fold(0, |word, byte| word << 8 | *byte as u32);
        let key: Vec<u32> = bytes.rchunks(4).map(word).collect();
        Self::from_key(&key)
    }

    fn from_key(key: &[u32]) -> Self {
        let mut s = vec![0u32; N];
        s[0] = 19_650_218;
        for i in 1..N {
            s[i] = 1_812_433_253u32.wrapping_mul(s[i - 1] ^ (s[i - 1] >> 30)).wrapping_add(i as u32);
        }
        let (mut i, mut j) = (1, 0);
        let mixed = |s: &[u32], i: usize, by: u32| s[i] ^ (s[i - 1] ^ (s[i - 1] >> 30)).wrapping_mul(by);
        for _ in 0..N.max(key.len()) {
            s[i] = mixed(&s, i, 1_664_525).wrapping_add(key[j]).wrapping_add(j as u32);
            i += 1;
            j = (j + 1) % key.len();
            if i == N {
                s[0] = s[N - 1];
                i = 1;
            }
        }
        for _ in 0..N - 1 {
            s[i] = mixed(&s, i, 1_566_083_941).wrapping_sub(i as u32);
            i += 1;
            if i == N {
                s[0] = s[N - 1];
                i = 1;
            }
        }
        s[0] = 0x8000_0000;
        Mersenne { state: s, at: N, spare: None }
    }

    fn word(&mut self) -> u32 {
        if self.at >= N {
            for i in 0..N {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % N] & 0x7fff_ffff);
                self.state[i] = self.state[(i + 397) % N] ^ (y >> 1) ^ if y & 1 == 1 { 0x9908_b0df } else { 0 };
            }
            self.at = 0;
        }
        let mut y = self.state[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// This many different numbers below `n`.
    pub fn sample(&mut self, n: usize, count: usize) -> Vec<usize> {
        let mut few = 21;
        if count > 5 {
            let mut power = 1;
            while power < count * 3 {
                power *= 4;
            }
            few += power;
        }
        let mut found = vec![];
        if n <= few {
            let mut pool: Vec<usize> = (0..n).collect();
            for i in 0..count {
                let j = self.below(n - i);
                found.push(pool[j]);
                pool[j] = pool[n - i - 1];
            }
        } else {
            while found.len() < count {
                let j = self.below(n);
                if !found.contains(&j) {
                    found.push(j);
                }
            }
        }
        found
    }

    /// Everything about its state, to compare worlds with.
    pub fn state(&self) -> Vec<f64> {
        let words = self.state.iter().map(|w| *w as f64);
        words.chain([self.at as f64, self.spare.unwrap_or(0.0)]).collect()
    }
}

impl Chance for Mersenne {
    fn unit(&mut self) -> f64 {
        let (a, b) = (self.word() >> 5, self.word() >> 6);
        (a as f64 * 67_108_864.0 + b as f64) * (1.0 / 9_007_199_254_740_992.0)
    }
    fn bell(&mut self) -> f64 {
        if let Some(spare) = self.spare.take() {
            return spare;
        }
        let around = self.unit() * TAU;
        let out = (-2.0 * ln(1.0 - self.unit())).sqrt();
        self.spare = Some(sin(around) * out);
        cos(around) * out
    }
    fn below(&mut self, n: usize) -> usize {
        let bits = usize::BITS - n.leading_zeros();
        loop {
            let r = (self.word() >> (32 - bits)) as usize;
            if r < n {
                return r;
            }
        }
    }
}
