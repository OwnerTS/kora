//! Typed plugin configuration options read from `manda.kdl` `PluginUseSpec`.
//!
//! Example consumer configuration in `manda.kdl`:
//! ```kdl
//! dep "kora/framework" path=".."
//! plugin "kora/framework" allow="sdk-read,manifest-emit,res-emit,asset-emit" {
//!     previews #true
//!     preview-exported #false
//!     strict-tokens #true
//!     strict-ripples #true
//!     strict-ime #true
//!     error-boundaries #true
//!     emit-report #true
//!     emit-report-asset #true
//!     compose-parity #true
//!     minify-kora #false
//! }
//! ```

pub const OPTION_KEYS: &[&str] = &[
    "previews",
    "preview-exported",
    "strict-tokens",
    "strict-ripples",
    "strict-ime",
    "error-boundaries",
    "emit-report",
    "emit-report-asset",
    "compose-parity",
    "minify-kora",
];

#[derive(Clone, Copy, Debug)]
pub struct PluginOptions {
    pub previews: bool,
    pub preview_exported: bool,
    pub strict_tokens: bool,
    pub strict_ripples: bool,
    pub strict_ime: bool,
    pub error_boundaries: bool,
    pub emit_report: bool,
    pub emit_report_asset: bool,
    pub compose_parity: bool,
    pub minify_kora: bool,
}

impl Default for PluginOptions {
    fn default() -> Self {
        Self {
            previews: true,
            preview_exported: false,
            strict_tokens: true,
            strict_ripples: true,
            strict_ime: true,
            error_boundaries: true,
            emit_report: true,
            emit_report_asset: false,
            compose_parity: true,
            minify_kora: false,
        }
    }
}

impl PluginOptions {
    pub fn should_emit_report(self) -> bool {
        self.emit_report && !self.minify_kora
    }

    pub fn should_emit_report_asset(self) -> bool {
        self.emit_report_asset && !self.minify_kora
    }

    pub fn should_emit_debug_meta(self) -> bool {
        self.compose_parity && !self.minify_kora
    }

    pub fn parse_bool(raw: &str) -> bool {
        !matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "false" | "0" | "no" | "off" | ""
        )
    }

    #[cfg(target_arch = "wasm32")]
    pub fn from_host() -> Self {
        let q = |key: &str, default: bool| -> bool {
            crate::host::query_option(key)
                .map(|v| Self::parse_bool(&v))
                .unwrap_or(default)
        };
        let d = Self::default();
        Self {
            previews: q("previews", d.previews),
            preview_exported: q("preview-exported", d.preview_exported),
            strict_tokens: q("strict-tokens", d.strict_tokens),
            strict_ripples: q("strict-ripples", d.strict_ripples),
            strict_ime: q("strict-ime", d.strict_ime),
            error_boundaries: q("error-boundaries", d.error_boundaries),
            emit_report: q("emit-report", d.emit_report),
            emit_report_asset: q("emit-report-asset", d.emit_report_asset),
            compose_parity: q("compose-parity", d.compose_parity),
            minify_kora: q("minify-kora", d.minify_kora),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_release_safe() {
        let d = PluginOptions::default();
        assert!(d.previews);
        assert!(!d.preview_exported);
        assert!(d.strict_tokens);
        assert!(d.strict_ripples);
        assert!(d.strict_ime);
        assert!(d.error_boundaries);
        assert!(d.should_emit_report());
        assert!(!d.should_emit_report_asset());
        assert!(d.should_emit_debug_meta());
    }

    #[test]
    fn minify_kora_disables_reports_and_debug_meta() {
        let o = PluginOptions {
            emit_report: true,
            emit_report_asset: true,
            compose_parity: true,
            minify_kora: true,
            ..PluginOptions::default()
        };
        assert!(!o.should_emit_report());
        assert!(!o.should_emit_report_asset());
        assert!(!o.should_emit_debug_meta());
    }

    #[test]
    fn parse_bool_handles_variants() {
        assert!(PluginOptions::parse_bool("true"));
        assert!(PluginOptions::parse_bool("1"));
        assert!(PluginOptions::parse_bool("yes"));
        assert!(!PluginOptions::parse_bool("false"));
        assert!(!PluginOptions::parse_bool("0"));
        assert!(!PluginOptions::parse_bool("OFF"));
    }
}
