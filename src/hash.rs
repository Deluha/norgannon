//! Our own 64-bit hash: the same on every machine. Popular ones are not.

use core::hash::{BuildHasher, Hasher};

/// A hash map. Never let its order reach a decision or the output: sort first.
pub type Map<K, V> = hashbrown::HashMap<K, V, Seed>;

/// Changes the order in every map, and must change nothing else. A test tries several.
#[derive(Clone, Copy)]
pub struct Seed(pub u64);

impl Seed {
    pub fn map<K, V>(self) -> Map<K, V> {
        Map::with_hasher(self)
    }
}

impl BuildHasher for Seed {
    type Hasher = Mixer;

    fn build_hasher(&self) -> Mixer {
        Mixer(self.0)
    }
}

pub struct Mixer(u64);

impl Mixer {
    fn add(&mut self, number: u64) {
        self.0 = mix(self.0 ^ number);
    }
}

impl Hasher for Mixer {
    /// Only the last step is a thorough one. The others lose nothing either.
    fn write(&mut self, bytes: &[u8]) {
        let last = in_words(bytes, |word| {
            self.0 = (self.0 ^ word).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            self.0 ^= self.0 >> 32;
        });
        self.add(last);
    }

    fn write_u32(&mut self, number: u32) {
        self.add(u64::from(number));
    }

    fn write_u64(&mut self, number: u64) {
        self.add(number);
    }

    fn write_usize(&mut self, number: usize) {
        self.add(number as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// Each bit of the number changes about half the bits of the result. The steps are those of
/// SplitMix64.
pub fn mix(number: u64) -> u64 {
    let mut x = number.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Hands on eight bytes at a time. Gives those that are left, with their number in front.
fn in_words(bytes: &[u8], mut each: impl FnMut(u64)) -> u64 {
    let (words, rest) = bytes.as_chunks();
    words.iter().for_each(|&word| each(u64::from_le_bytes(word)));
    rest.iter().fold(rest.len() as u64, |sum, &byte| sum << 8 | u64::from(byte))
}

/// The hash of some bytes, always without a seed, for what is printed.
pub fn of_bytes(bytes: &[u8]) -> u64 {
    let mut mixer = Mixer(0);
    let last = in_words(bytes, |word| mixer.add(word));
    mixer.add(last);
    mixer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes on the screen are made from these, so they must never change.
    #[test]
    fn the_same_everywhere() {
        assert_eq!(of_bytes(b""), PINNED[0]);
        assert_eq!(of_bytes(b"job \n started"), PINNED[1]);
        assert_ne!(of_bytes(b"a\0"), of_bytes(b"a"));
        assert_ne!(of_bytes(b"\0a"), of_bytes(b"a"));
    }

    const PINNED: [u64; 2] = [16294208416658607535, 7795129995620020672];
}
