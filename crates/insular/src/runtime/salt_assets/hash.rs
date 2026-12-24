/// Stable 64-bit FNV-1a hasher.
///
/// This is used instead of the standard library hasher so that salt bundle
/// names stay identical across Rust toolchain versions, keeping builds
/// byte-reproducible.
pub(super) struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    pub(super) fn new() -> Self {
        Self {
            state: Self::OFFSET_BASIS,
        }
    }

    pub(super) fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    pub(super) fn finish(&self) -> u64 {
        self.state
    }
}
