//! Version and build metadata baked in by `build.rs`.

use serde::Serialize;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_NUMBER: &str = env!("WELLSTUB_BUILD_NUMBER");
pub const COMMIT: &str = env!("WELLSTUB_COMMIT");
pub const BUILD_DATE: &str = env!("WELLSTUB_BUILD_DATE");
pub const TARGET: &str = env!("WELLSTUB_TARGET");

#[derive(Debug, Clone, Serialize)]
pub struct BuildInfo {
    pub version: &'static str,
    pub build_number: &'static str,
    pub commit: &'static str,
    pub build_date: &'static str,
    pub target: &'static str,
    /// SemVer with build metadata, e.g. `1.0.0+build.42.abc1234`.
    pub full_version: String,
}

pub fn build_info() -> BuildInfo {
    let short: String = COMMIT.chars().take(7).collect();
    BuildInfo {
        version: VERSION,
        build_number: BUILD_NUMBER,
        commit: COMMIT,
        build_date: BUILD_DATE,
        target: TARGET,
        full_version: format!("{VERSION}+build.{BUILD_NUMBER}.{short}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_version_has_build_metadata() {
        let info = build_info();
        assert!(info.full_version.starts_with(VERSION));
        assert!(info.full_version.contains("+build."));
        assert_eq!(info.build_date.len(), 10);
    }
}
