//! Events in any order, also late ones about what is closed. The seeds are fixed.

mod queue;
mod watch;

const SEEDS: u64 = 300;
const STEPS: usize = 300;

/// The generator "xorshift64*".
struct Random(u64);

impl Random {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) % end
    }
}
