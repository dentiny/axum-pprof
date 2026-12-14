const DEFAULT_PROFILE_SECONDS: u64 = 10;
const DEFAULT_MAX_PROFILE_SECONDS: u64 = 120;
const DEFAULT_SAMPLE_FREQUENCY: i32 = 99;
const DEFAULT_MAX_SAMPLE_FREQUENCY: i32 = 1_000;
const DEFAULT_BLOCKLIST: &[&str] = &["libc", "libgcc", "pthread", "vdso"];

/// Configuration for profiling endpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    default_seconds: u64,
    max_seconds: u64,
    default_frequency: i32,
    max_frequency: i32,
    blocklist: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            default_seconds: DEFAULT_PROFILE_SECONDS,
            max_seconds: DEFAULT_MAX_PROFILE_SECONDS,
            default_frequency: DEFAULT_SAMPLE_FREQUENCY,
            max_frequency: DEFAULT_MAX_SAMPLE_FREQUENCY,
            blocklist: DEFAULT_BLOCKLIST
                .iter()
                .map(|entry| (*entry).to_owned())
                .collect(),
        }
    }
}

impl Config {
    /// Create a configuration with default limits:
    /// 10s default / 120s max duration, 99 Hz default / 1000 Hz max frequency,
    /// and blocklist `["libc", "libgcc", "pthread", "vdso"]`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the default CPU capture duration in seconds (clamped to at least 1).
    #[must_use]
    pub fn default_seconds(mut self, seconds: u64) -> Self {
        self.default_seconds = seconds.max(1);
        self
    }

    /// Set the maximum CPU capture duration in seconds (clamped to at least 1).
    #[must_use]
    pub fn max_seconds(mut self, seconds: u64) -> Self {
        self.max_seconds = seconds.max(1);
        self
    }

    /// Set the default CPU sampling frequency in Hz (clamped to at least 1).
    #[must_use]
    pub fn default_frequency(mut self, frequency: i32) -> Self {
        self.default_frequency = frequency.max(1);
        self
    }

    /// Set the maximum CPU sampling frequency in Hz (clamped to at least 1).
    #[must_use]
    pub fn max_frequency(mut self, frequency: i32) -> Self {
        self.max_frequency = frequency.max(1);
        self
    }

    /// Replace the pprof library blocklist used during CPU sampling.
    #[must_use]
    pub fn blocklist<I, S>(mut self, entries: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.blocklist = entries.into_iter().map(Into::into).collect();
        self
    }

    #[cfg(any(
        test,
        all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )
    ))]
    pub(crate) fn resolve_seconds(&self, requested: Option<u64>) -> u64 {
        let max_seconds = self.max_seconds.max(1);
        requested
            .unwrap_or(self.default_seconds)
            .clamp(1, max_seconds)
    }

    #[cfg(any(
        test,
        all(
            unix,
            feature = "cpu",
            any(feature = "flamegraph", feature = "protobuf")
        )
    ))]
    pub(crate) fn resolve_frequency(&self, requested: Option<i32>) -> i32 {
        let max_frequency = self.max_frequency.max(1);
        requested
            .unwrap_or(self.default_frequency)
            .clamp(1, max_frequency)
    }

    #[cfg(all(
        unix,
        feature = "cpu",
        any(feature = "flamegraph", feature = "protobuf")
    ))]
    pub(crate) fn blocklist_entries(&self) -> &[String] {
        &self.blocklist
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_clamps_values() {
        let cfg = Config::new()
            .default_seconds(0)
            .max_seconds(30)
            .default_frequency(0)
            .max_frequency(250);

        assert_eq!(cfg.resolve_seconds(None), 1);
        assert_eq!(cfg.resolve_seconds(Some(0)), 1);
        assert_eq!(cfg.resolve_seconds(Some(999)), 30);
        assert_eq!(cfg.resolve_seconds(Some(15)), 15);

        assert_eq!(cfg.resolve_frequency(None), 1);
        assert_eq!(cfg.resolve_frequency(Some(-5)), 1);
        assert_eq!(cfg.resolve_frequency(Some(5000)), 250);
        assert_eq!(cfg.resolve_frequency(Some(100)), 100);
    }

    #[test]
    fn config_defaults_match_documented_values() {
        let cfg = Config::default();
        assert_eq!(cfg.resolve_seconds(None), 10);
        assert_eq!(cfg.resolve_seconds(Some(300)), 120);
        assert_eq!(cfg.resolve_frequency(None), 99);
        assert_eq!(cfg.resolve_frequency(Some(5000)), 1000);
        assert_eq!(cfg.blocklist, vec!["libc", "libgcc", "pthread", "vdso"]);
    }
}
