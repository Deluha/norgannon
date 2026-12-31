//! Random numbers from a fixed seed, in whole numbers only, so that every system makes the same
//! logs. The logarithms and powers of the maths library differ from one system to the next.

use std::ops::Range;

/// The generator called splitmix64.
pub struct Random(u64);

/// 600 to the power of 1/2, 1/4, 1/8 and so on, as fractions with 24 binary digits.
const ROOTS: [u64; 20] = {
    let mut roots = [0; 20];
    let mut root = 600 << 24;
    let mut i = 0;
    while i < roots.len() {
        root = u64::isqrt(root << 24);
        roots[i] = root;
        i += 1;
    }
    roots
};

impl Random {
    /// Each log has its own numbers, whatever else is made before it.
    pub fn named(name: &str) -> Self {
        let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        Self(name.bytes().fold(0xcbf2_9ce4_8422_2325, mix))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Any whole number of the range, each as likely as the next.
    pub fn range(&mut self, range: Range<i64>) -> i64 {
        let size = range.end - range.start;
        assert!(size > 0, "nothing to choose from");
        range.start + ((u128::from(self.next()) * size as u128) >> 64) as i64
    }

    pub fn index(&mut self, len: usize) -> usize {
        self.range(0..len as i64) as usize
    }

    /// True this many times in a thousand.
    pub fn chance(&mut self, thousandths: i64) -> bool {
        self.range(0..1000) < thousandths
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.index(from.len())]
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, self.index(i + 1));
        }
    }

    /// The wait for something that may happen at any moment: how long it has been says nothing
    /// about how long it will be. Von Neumann's method, which needs comparisons only.
    pub fn wait(&mut self, mean: i64) -> i64 {
        let mut whole = 0;
        loop {
            let first = (self.next() >> 32) as i64;
            let (mut last, mut falling) = (first, 1);
            loop {
                let next = (self.next() >> 32) as i64;
                if next >= last {
                    break;
                }
                last = next;
                falling += 1;
            }
            if falling % 2 == 1 {
                return (((whole << 32) + first) * mean) >> 32;
            }
            whole += 1;
        }
    }

    /// Between 100 and 60,000, where 100 to 200 is as likely as 1,000 to 2,000.
    pub fn spread(&mut self) -> i64 {
        let bits = self.next();
        let mut value = 100 << 24;
        for (i, root) in ROOTS.iter().enumerate() {
            if bits >> i & 1 == 1 {
                value = (value * root) >> 24;
            }
        }
        (value >> 24) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_spread_as_promised() {
        let mut random = Random::named("test");
        let mut waits: Vec<i64> = (0..100_000).map(|_| random.wait(1000)).collect();
        waits.sort_unstable();
        let mean = waits.iter().sum::<i64>() / 100_000;
        assert!((980..1020).contains(&mean), "{mean}");
        assert!((680..706).contains(&waits[50_000]), "the middle is the logarithm of 2");

        let mut spread: Vec<i64> = (0..100_000).map(|_| random.spread()).collect();
        spread.sort_unstable();
        assert!(spread[0] >= 99 && spread[99_999] < 60_000);
        assert!((2380..2520).contains(&spread[50_000]), "the middle is 100 times the root of 600");
        assert!((480..510).contains(&spread[25_000]));

        let mut seen = [0; 7];
        for _ in 0..70_000 {
            seen[random.index(7)] += 1;
        }
        assert!(seen.iter().all(|n| (9_600..10_400).contains(n)), "{seen:?}");
    }
}
