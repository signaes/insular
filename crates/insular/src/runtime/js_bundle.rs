//! Shared helpers for client bundle generation.

/// Stable 64-bit FNV-1a hasher.
///
/// Used by client bundle generators so bundle names stay identical across
/// Rust toolchain versions and builds stay byte-reproducible.
pub(crate) struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    pub(crate) fn new() -> Self {
        Self {
            state: Self::OFFSET_BASIS,
        }
    }

    pub(crate) fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    pub(crate) fn finish(&self) -> u64 {
        self.state
    }
}

/// Strip ESM `import` and `export` syntax so transpiled modules can be
/// concatenated into one browser bundle.
pub(crate) fn strip_module_borders(source: &str) -> String {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_start();
            let leading_spaces = &line[..line.len() - trimmed.len()];

            if trimmed.starts_with("import ") {
                return None;
            }

            match trimmed.strip_prefix("export ") {
                Some(rest) if rest.starts_with('{') => None,
                Some(rest) => Some(format!("{leading_spaces}{rest}")),
                None => Some(line.to_string()),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
