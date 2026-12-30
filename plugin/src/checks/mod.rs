//! Phase 2 (`check`) static diagnostic rules (`KORA001`–`KORA012`) with LSP quick-fixes.
//!
//! When `allow="fs-read:..."` is granted, `run_check_with_source` enriches AST summary checks
//! with exact source line/column spans, receiver-qualified calls, `if api >= 33/34:` guard
//! detection, `defer` balance (`KORA010`), IME/focus checks (`KORA009`), hardcoded hex color
//! detection (`KORA011`), and deprecated Android/Kora API detection (`KORA012`).

pub mod rules;

use std::collections::BTreeSet;

use crate::cbor::Val;
use crate::options::PluginOptions;

#[derive(Clone, Copy, Debug, Default)]
pub struct SdkCaps {
    pub has_activity: Option<bool>,
    pub has_runtime_shader: Option<bool>,
    pub has_back_anim_callback: Option<bool>,
}

pub fn run_check(
    mod_path: &str,
    fns: &[Val],
    types: &[Val],
    imports: &[Val],
    component_names: &[String],
    opts: PluginOptions,
    sdk_caps: SdkCaps,
    source_text: Option<&str>,
) -> Vec<Vec<u8>> {
    let mut diags = Vec::new();
    let has_log_import = imports.iter().any(|im| {
        matches!(im, Val::Text(s) if s == "Log" || s == "android.util.Log" || s.ends_with(".Log"))
    });
    let in_tokens_pkg = mod_path.contains("tokens/")
        || mod_path.contains("tokens\\")
        || mod_path.ends_with("generated_tokens.manda")
        || mod_path.ends_with("color_scheme.manda")
        || mod_path.ends_with("hct.manda")
        || mod_path.ends_with("dynamic_color.manda");

    let mut seen_kora004_api: BTreeSet<&'static str> = BTreeSet::new();

    let src_has_api33_guard = source_text.is_some_and(rules::has_api_guard_33);
    let src_has_api34_guard = source_text.is_some_and(rules::has_api_guard_34);

    // Import-level checks (KORA003 & KORA004).
    for im in imports {
        let Some(imp) = im.as_str() else { continue };
        rules::check_import(
            mod_path,
            imp,
            opts,
            sdk_caps,
            src_has_api33_guard,
            src_has_api34_guard,
            &mut seen_kora004_api,
            &mut diags,
        );
    }

    // Function & method checks (KORA001–KORA007).
    let has_source = source_text.is_some();
    for f in fns {
        rules::check_fn(
            mod_path,
            f,
            None,
            has_log_import,
            has_source,
            component_names,
            opts,
            src_has_api33_guard,
            src_has_api34_guard,
            &mut seen_kora004_api,
            &mut diags,
        );
    }

    for td in types {
        let tname = td.get_str("name").unwrap_or("?");
        if !tname.starts_with("Preview_") {
            for m in td.get_array("methods").unwrap_or(&[]) {
                rules::check_fn(
                    mod_path,
                    m,
                    Some(tname),
                    has_log_import,
                    has_source,
                    component_names,
                    opts,
                    src_has_api33_guard,
                    src_has_api34_guard,
                    &mut seen_kora004_api,
                    &mut diags,
                );
            }
        }
        if opts.strict_tokens {
            rules::check_attrs_for_symbols(mod_path, td.get_array("attrs").unwrap_or(&[]), &mut diags);
            for fld in td.get_array("fields").unwrap_or(&[]) {
                rules::check_attrs_for_symbols(mod_path, fld.get_array("attrs").unwrap_or(&[]), &mut diags);
            }
        }
    }

    // Source-enriched checks (exact lines, receivers, defer balance, IME/focus, colors, deprecated APIs).
    if let Some(src) = source_text {
        rules::check_source_text(mod_path, src, in_tokens_pkg, opts, &mut diags);
    }

    diags
}
