//! `kora` compiler plugin v1.1.0 (WebAssembly Component Model).
//!
//! Full Kora MD3e retained-reactive compiler pipeline over MandaLang's WIT ABI 1:
//! - Phase 0 (`map-foreign`): `.kora` declarative DSL -> pure retained `kora.core`/`kora.md3e`/
//!   `kora.layout` GL-26 code + line/column source map (69+ widgets, control flow, `derived`,
//!   two-way `<=>`, lambdas, custom components, slots, zero Compose artifacts).
//! - Phase 1 (`frontend`): module metadata constants + rich `Preview_<Fn>` Activities with
//!   `dark`/`fontScale`/`seed`/`widthDp`/`heightDp`/`device` and `ErrorBoundary.runSafe`.
//! - Phase 2 (`check`): static diagnostics `KORA001`–`KORA012` with `end_col`, multi-fix LSP
//!   quick-fixes, fuzzy Levenshtein suggestions, and optional `fs-read` source enrichment.
//! - Phase 3 (`lower`): type-safe `@kora_error_boundary` guards (`bool->false`, `f32->0.0f`,
//!   `i64->0`, `f64->0.0`, `i32->-1`, `void->return`) + debug metadata toggles.
//! - Phase 4 (`pack`): release-safe preview manifest entries (`exported=#false` by default),
//!   gated `values/kora_report_*.kdl` & `meta-data`, and opt-in `assets/kora_build_report_*.kdl`.

mod cbor;
mod checks;
mod dsl;
mod fuzzy;
mod options;
mod phases;
mod symbols;

use cbor::{
    Val, cbor_kv_str, cbor_kv_uint, cbor_map, cbor_str, cbor_str_array, decode, empty_map,
};
use checks::{SdkCaps, run_check};
use dsl::map_kora_file;
use options::{OPTION_KEYS, PluginOptions};
use phases::{frontend::run_frontend, lower::run_lower, pack::run_pack};

#[cfg(target_arch = "wasm32")]
wit_bindgen::generate!({
    path: "wit/plugin.wit",
    world: "manda-plugin",
});

#[cfg(target_arch = "wasm32")]
use exports::manda::plugin::plugin::Guest;
#[cfg(target_arch = "wasm32")]
use manda::plugin::host::{self, ModuleRef, SdkRef};

const PHASE_FRONTEND: u32 = 1;
const PHASE_CHECK: u32 = 2;
const PHASE_LOWER: u32 = 3;
const PHASE_PACK: u32 = 4;

/// Returns CBOR plugin descriptor in canonical RFC 8949 §4.2.1 key order
/// (length-first, then bytewise lex).
pub fn describe_cbor() -> Vec<u8> {
    let mut out = Vec::new();
    cbor_map(&mut out, 9);
    // len 4
    cbor_kv_str(&mut out, "name", "kora");
    // len 5
    cbor_str(&mut out, "attrs");
    cbor_str_array(
        &mut out,
        &[
            "kora_component",
            "kora_state",
            "kora_preview",
            "kora_draw",
            "kora_measure",
            "kora_frame_hot",
            "kora_error_boundary",
        ],
    );
    cbor_str(&mut out, "needs");
    cbor_str_array(&mut out, &["sdk-read", "manifest-emit", "res-emit", "asset-emit"]);
    // len 6
    cbor_str(&mut out, "phases");
    cbor_str_array(&mut out, &["map-foreign", "frontend", "check", "lower", "pack"]);
    // len 7
    cbor_kv_uint(&mut out, "abi_ver", 1);
    cbor_kv_str(&mut out, "version", "1.1.0");
    // len 8
    cbor_str(&mut out, "provides");
    cbor_str_array(
        &mut out,
        &[
            "kora-dsl",
            "kora-reactivity",
            "kora-diagnostics",
            "kora-previews",
            "kora-reports",
        ],
    );
    // len 9
    cbor_str(&mut out, "file_exts");
    cbor_str_array(&mut out, &[".kora"]);
    // len 11
    cbor_str(&mut out, "option_keys");
    cbor_str_array(&mut out, OPTION_KEYS);
    out
}

fn handle_map_file(ext: &str, path: &str, content: &[u8], opts: PluginOptions) -> Result<Vec<u8>, String> {
    if !ext.eq_ignore_ascii_case(".kora") {
        return Ok(empty_map());
    }
    let text = std::str::from_utf8(content)
        .map_err(|e| format!("Invalid UTF-8 in .kora file '{}': {}", path, e))?;
    let res = map_kora_file(path, text, opts)?;
    Ok(res.to_cbor())
}

#[allow(clippy::too_many_arguments)]
fn handle_phase(
    phase: u32,
    mod_name: &str,
    mod_path: &str,
    mod_pkg: Option<&str>,
    summary: &Val,
    req: &Val,
    opts: PluginOptions,
    sdk_caps: SdkCaps,
    source_text: Option<&str>,
) -> (Vec<u8>, Vec<Vec<u8>>) {
    let fns = summary.get_array("functions").unwrap_or(&[]);
    let types = summary.get_array("types").unwrap_or(&[]);
    let imports = summary.get_array("imports").unwrap_or(&[]);
    let component_names = collect_component_names(fns, types, req);

    match phase {
        PHASE_FRONTEND => (
            run_frontend(mod_name, fns, types, imports, opts, sdk_caps),
            Vec::new(),
        ),
        PHASE_CHECK => (
            empty_map(),
            run_check(
                mod_path,
                fns,
                types,
                imports,
                &component_names,
                opts,
                sdk_caps,
                source_text,
            ),
        ),
        PHASE_LOWER => (
            run_lower(mod_name, mod_pkg, fns, types, imports, opts),
            Vec::new(),
        ),
        PHASE_PACK => (
            run_pack(mod_name, mod_pkg, summary, fns, types, opts),
            Vec::new(),
        ),
        _ => (empty_map(), Vec::new()),
    }
}

fn collect_component_names(fns: &[Val], types: &[Val], req: &Val) -> Vec<String> {
    let mut names = Vec::new();
    let mut push_unique = |n: &str| {
        if !names.iter().any(|x: &String| x == n) {
            names.push(n.to_string());
        }
    };
    for f in fns {
        if checks::rules::has_attr(f, "kora_component")
            && let Some(n) = f.get_str("name")
        {
            push_unique(n);
        }
    }
    for td in types {
        for m in td.get_array("methods").unwrap_or(&[]) {
            if checks::rules::has_attr(m, "kora_component")
                && let Some(n) = m.get_str("name")
            {
                push_unique(n);
            }
        }
    }
    if let Some(Val::Map(peers)) = req.get("peer_fn_attrs") {
        for (fname, attrs_val) in peers {
            if let Val::Array(attrs) = attrs_val
                && attrs.iter().any(|a| matches!(a, Val::Text(s) if s == "kora_component"))
            {
                push_unique(fname);
            }
        }
    }
    names.sort();
    names
}

#[cfg(target_arch = "wasm32")]
struct KoraPlugin;

#[cfg(target_arch = "wasm32")]
impl Guest for KoraPlugin {
    fn describe() -> Vec<u8> {
        describe_cbor()
    }

    fn map_file(ext: String, path: String, content: Vec<u8>) -> Result<Vec<u8>, String> {
        let opts = PluginOptions::from_host();
        handle_map_file(&ext, &path, &content, opts)
    }

    fn run_phase(
        phase: u32,
        module: &ModuleRef,
        sdk: &SdkRef,
        req_cbor: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let summary_bytes = module.summary_cbor();
        let summary = decode(&summary_bytes)?;
        let req = decode(&req_cbor).unwrap_or(Val::Null);
        let mod_name = module.name();
        let mod_path = module.path();
        let mod_pkg = module.package_name();
        let opts = PluginOptions::from_host();
        let sdk_caps = if sdk.has_class("java/lang/Object") {
            SdkCaps {
                has_activity: Some(sdk.has_class("android/app/Activity")),
                has_runtime_shader: Some(sdk.has_class("android/graphics/RuntimeShader")),
                has_back_anim_callback: Some(sdk.has_class("android/window/OnBackAnimationCallback")),
            }
        } else if sdk.has_class("Ljava/lang/Object;") {
            SdkCaps {
                has_activity: Some(sdk.has_class("Landroid/app/Activity;")),
                has_runtime_shader: Some(sdk.has_class("Landroid/graphics/RuntimeShader;")),
                has_back_anim_callback: Some(sdk.has_class("Landroid/window/OnBackAnimationCallback;")),
            }
        } else if sdk.has_class("java.lang.Object") {
            SdkCaps {
                has_activity: Some(sdk.has_class("android.app.Activity")),
                has_runtime_shader: Some(sdk.has_class("android.graphics.RuntimeShader")),
                has_back_anim_callback: Some(sdk.has_class("android.window.OnBackAnimationCallback")),
            }
        } else {
            SdkCaps::default()
        };

        // Opportunistically read module source for high-precision checks when `allow="fs-read:..."` is granted.
        let source_text = if phase == PHASE_CHECK && !mod_path.is_empty() && !mod_path.starts_with("__plugin/") {
            host::read_project_file(&mod_path)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
        } else {
            None
        };

        let (resp, diags) = handle_phase(
            phase,
            &mod_name,
            &mod_path,
            mod_pkg.as_deref(),
            &summary,
            &req,
            opts,
            sdk_caps,
            source_text.as_deref(),
        );
        for d in diags {
            host::emit_diagnostic(&d);
        }
        Ok(resp)
    }
}

#[cfg(target_arch = "wasm32")]
export!(KoraPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_attr(name: &str, line: u64, col: u64) -> Val {
        Val::Map(vec![
            ("name".into(), Val::Text(name.into())),
            ("positional".into(), Val::Array(vec![])),
            ("named".into(), Val::Map(vec![])),
            ("line".into(), Val::Uint(line)),
            ("col".into(), Val::Uint(col)),
        ])
    }

    fn mk_attr_map(name: &str, named: Vec<(&str, Val)>, line: u64) -> Val {
        Val::Map(vec![
            ("name".into(), Val::Text(name.into())),
            ("positional".into(), Val::Array(vec![])),
            (
                "named".into(),
                Val::Map(named.into_iter().map(|(k, v)| (k.into(), v)).collect()),
            ),
            ("line".into(), Val::Uint(line)),
            ("col".into(), Val::Uint(1)),
        ])
    }

    fn mk_fn(
        name: &str,
        ret: &str,
        attrs: Vec<Val>,
        calls: Vec<&str>,
        params: Vec<(&str, &str, bool)>,
    ) -> Val {
        Val::Map(vec![
            ("name".into(), Val::Text(name.into())),
            ("return_type".into(), Val::Text(ret.into())),
            ("is_static".into(), Val::Bool(false)),
            ("attrs".into(), Val::Array(attrs)),
            ("calls".into(), Val::Array(calls.into_iter().map(|c| Val::Text(c.into())).collect())),
            (
                "params".into(),
                Val::Array(
                    params
                        .into_iter()
                        .map(|(pn, pt, hd)| {
                            Val::Map(vec![
                                ("name".into(), Val::Text(pn.into())),
                                ("type".into(), Val::Text(pt.into())),
                                ("has_default".into(), Val::Bool(hd)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    fn mk_summary(imports: Vec<&str>, fns: Vec<Val>, types: Vec<Val>) -> Val {
        Val::Map(vec![
            ("name".into(), Val::Text("Demo".into())),
            ("package".into(), Val::Text("kora.demo".into())),
            ("imports".into(), Val::Array(imports.into_iter().map(|s| Val::Text(s.into())).collect())),
            ("types".into(), Val::Array(types)),
            ("functions".into(), Val::Array(fns)),
        ])
    }

    fn diag_codes(diags: &[Vec<u8>]) -> Vec<(String, String)> {
        diags
            .iter()
            .map(|b| {
                let dv = decode(b).unwrap();
                (
                    dv.get_str("code").unwrap().to_string(),
                    dv.get_str("level").unwrap().to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn describe_v110_matches_contract() {
        let bytes = describe_cbor();
        let v = decode(&bytes).unwrap();
        assert_eq!(v.get_u64("abi_ver"), Some(1));
        assert_eq!(v.get_str("name"), Some("kora"));
        assert_eq!(v.get_str("version"), Some("1.1.0"));
        assert_eq!(v.get_array("phases").unwrap().len(), 5);
        assert_eq!(v.get_array("attrs").unwrap().len(), 7);
        assert_eq!(v.get_array("option_keys").unwrap().len(), OPTION_KEYS.len());
    }

    #[test]
    fn map_file_handles_ext_and_utf8() {
        assert_eq!(handle_map_file(".txt", "r.txt", b"hi", PluginOptions::default()).unwrap(), empty_map());
        assert!(handle_map_file(".kora", "bad.kora", &[0xFF, 0xFE], PluginOptions::default()).is_err());
        let ok = handle_map_file(".KORA", "mini.kora", b"component Mini:\n    Text(\"Hi\")\n", PluginOptions::default()).unwrap();
        let v = decode(&ok).unwrap();
        assert!(v.get_str("code").unwrap().contains("fn Mini() -> i32:"));
        assert!(!v.get_array("mappings").unwrap().is_empty());
    }

    #[test]
    fn check_emits_kora001_through_kora007_with_dedup_and_tight_exemptions() {
        let summary = mk_summary(
            vec!["android.util.Log", "androidx.compose.material.icons.Icons.Default", "android.graphics.RuntimeShader"],
            vec![
                mk_fn("drawBad", "void", vec![mk_attr("kora_draw", 10, 1)], vec!["set", "toggle", "Paint", "split", "Matrix"], vec![]),
                mk_fn("previewBad", "i32", vec![mk_attr("kora_preview", 20, 1)], vec![], vec![("x", "i32", false)]),
                mk_fn("symBad", "void", vec![mk_attr("kora_component", 30, 1)], vec!["Symbol.WAND_STARZ", "RuntimeShader"], vec![]),
                mk_fn("entryPoint", "i32", vec![mk_attr("kora_component", 40, 1)], vec![], vec![]),
                mk_fn("hotBad", "void", vec![mk_attr("kora_frame_hot", 50, 1)], vec!["sleep", "saveLayer", "d", "BitmapFactory.decodeFile"], vec![]),
                mk_fn("onboarding", "void", vec![], vec!["symBad"], vec![]), // NOT exempt anymore!
                mk_fn("createString", "void", vec![], vec!["symBad"], vec![]), // wait: camelPrefix `create` + `S` IS exempt!
                mk_fn("buildSafe", "void", vec![], vec!["symBad"], vec![]),
                mk_fn("withCtx", "void", vec![], vec!["symBad"], vec![("ctx", "KoraContext", false)]),
            ],
            vec![],
        );
        let (_, diags) = handle_phase(
            PHASE_CHECK,
            "Demo",
            "Demo.manda",
            Some("kora.demo"),
            &summary,
            &Val::Null,
            PluginOptions::default(),
            SdkCaps { has_activity: Some(true), has_runtime_shader: Some(true), has_back_anim_callback: Some(true) },
            None,
        );
        let codes = diag_codes(&diags);
        for expected in ["KORA001", "KORA002", "KORA003", "KORA004", "KORA005", "KORA006", "KORA007"] {
            assert!(codes.iter().any(|(c, _)| c == expected), "missing {expected}: {codes:?}");
        }
        // KORA004 deduplicates RuntimeShader import + call!
        let k4_count = codes.iter().filter(|(c, _)| c == "KORA004").count();
        assert_eq!(k4_count, 2, "expected entryPoint + 1 deduped RuntimeShader: {k4_count}");
        // KORA005 must NOT trigger on bare `d`!
        let k5_msgs: Vec<_> = diags.iter().map(|b| decode(b).unwrap()).filter(|d| d.get_str("code") == Some("KORA005")).map(|d| d.get_str("message").unwrap().to_string()).collect();
        assert!(k5_msgs.iter().all(|m| !m.contains("'d'")), "bare 'd' false positive: {k5_msgs:?}");
        assert!(k5_msgs.iter().any(|m| m.contains("saveLayer")));
        assert!(k5_msgs.iter().any(|m| m.contains("decodeFile")));
        // `onboarding` is NOT exempt from KORA006!
        let k6_msgs: Vec<_> = diags.iter().map(|b| decode(b).unwrap()).filter(|d| d.get_str("code") == Some("KORA006")).map(|d| d.get_str("message").unwrap().to_string()).collect();
        assert!(k6_msgs.iter().any(|m| m.contains("onboarding")), "onboarding should fail KORA006: {k6_msgs:?}");
    }

    #[test]
    fn check_source_text_emits_kora008_through_kora012_and_skips_paint_set() {
        let src = r#"
class MyDelegate:
    @kora_draw
    override fn onDraw(ctx: KoraContext, nodeId: i32, canvas: Canvas, w: f32, h: f32):
        rect.set(0.0f, 0.0f, w, h)
        count.set(1)
        val icon = Symbol.EXPAND_MORE
        val badColor = 0xFF6750A4
    fn badIme(imm: InputMethodManager, v: EditText):
        imm.showSoftInput(v, InputMethodManager.SHOW_IMPLICIT)
        win.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE)
    fn unbalanced(ctx: KoraContext):
        ctx.pushParent(1)
        val x = 2
    fn deprecatedApi(win: Window):
        win.setStatusBarColor(0)
"#;
        let summary = mk_summary(
            vec!["android.graphics.RuntimeShader"],
            vec![mk_fn("onDraw", "void", vec![mk_attr("kora_draw", 3, 5)], vec!["set"], vec![])],
            vec![],
        );
        let src_with_guard = format!("if api >= 33:\n    pass\n{src}");
        let (_, diags) = handle_phase(
            PHASE_CHECK,
            "Sample",
            "src/sample.manda",
            Some("kora.sample"),
            &summary,
            &Val::Null,
            PluginOptions::default(),
            SdkCaps::default(),
            Some(&src_with_guard),
        );
        let parsed: Vec<_> = diags.iter().map(|b| decode(b).unwrap()).collect();
        // KORA004 suppressed by `if api >= 33:` guard!
        assert!(!parsed.iter().any(|d| d.get_str("code") == Some("KORA004")));
        // KORA001 flags `count.set(1)` and NOT `rect.set(...)`!
        let k1: Vec<_> = parsed.iter().filter(|d| d.get_str("code") == Some("KORA001")).collect();
        assert_eq!(k1.len(), 1);
        assert!(k1[0].get_str("message").unwrap().contains("count.set"));
        // KORA003 fuzzy suggests KEYBOARD_ARROW_DOWN!
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA003") && d.get_str("help").unwrap_or("").contains("KEYBOARD_ARROW_DOWN")));
        // KORA009 IME checks!
        assert!(parsed.iter().filter(|d| d.get_str("code") == Some("KORA009")).count() >= 2);
        // KORA010 missing defer popParent!
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA010") && d.get_array("quick_fixes").is_some()));
        // KORA011 hardcoded hex color!
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA011") && d.get_str("message").unwrap().contains("primary")));
        // KORA012 deprecated setStatusBarColor!
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA012")));
    }

    #[test]
    fn lower_fixes_all_primitive_return_types() {
        assert_eq!(phases::lower::default_return_for_type("void"), "return");
        assert_eq!(phases::lower::default_return_for_type("bool"), "return false");
        assert_eq!(phases::lower::default_return_for_type("f32"), "return 0.0f");
        assert_eq!(phases::lower::default_return_for_type("f64"), "return 0.0");
        assert_eq!(phases::lower::default_return_for_type("i64"), "return 0");
        assert_eq!(phases::lower::default_return_for_type("i32"), "return -1");
        assert_eq!(phases::lower::default_return_for_type("String"), "return null");

        let summary = mk_summary(
            vec!["kora.core.KoraContext"],
            vec![
                mk_fn("fBool", "bool", vec![mk_attr("kora_error_boundary", 1, 1)], vec![], vec![]),
                mk_fn("fFloat", "f32", vec![mk_attr("kora_error_boundary", 2, 1)], vec![], vec![]),
                mk_fn("fLong", "i64", vec![mk_attr("kora_error_boundary", 3, 1)], vec![], vec![]),
                mk_fn("fDouble", "f64", vec![mk_attr("kora_error_boundary", 4, 1)], vec![], vec![]),
            ],
            vec![],
        );
        let (lo_bytes, _) = handle_phase(PHASE_LOWER, "Prim", "Prim.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), None);
        let lo = decode(&lo_bytes).unwrap();
        let patches = lo.get_array("patches").unwrap();
        assert!(patches[0].get_str("prefix").unwrap().contains("return false"));
        assert!(patches[1].get_str("prefix").unwrap().contains("return 0.0f"));
        assert!(patches[2].get_str("prefix").unwrap().contains("return 0"));
        assert!(patches[3].get_str("prefix").unwrap().contains("return 0.0"));
    }

    #[test]
    fn frontend_rich_preview_has_no_deprecated_bar_calls_and_wraps_error_boundary() {
        let summary = mk_summary(
            vec!["android.app.Activity", "kora.core.KoraContext", "kora.core.ErrorBoundary", "kora.tokens.DynamicColor", "kora.layout.KoraLayout", "kora.core.NodePool"],
            vec![mk_fn(
                "HeroCard",
                "i32",
                vec![
                    mk_attr("kora_component", 5, 1),
                    mk_attr_map(
                        "kora_preview",
                        vec![
                            ("name", Val::Text("Hero Dark".into())),
                            ("dark", Val::Bool(true)),
                            ("fontScale", Val::Float(1.3)),
                            ("seed", Val::Uint(0xFF6750A4)),
                            ("device", Val::Text("tablet".into())),
                        ],
                        6,
                    ),
                ],
                vec![],
                vec![],
            )],
            vec![],
        );
        let (fe_bytes, _) = handle_phase(PHASE_FRONTEND, "Hero", "Hero.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), None);
        let code = decode(&fe_bytes).unwrap().get_str("code").unwrap().to_string();
        assert!(code.contains("class Preview_HeroCard extends Activity:"));
        assert!(code.contains("__pctx.setDark(true)"));
        assert!(code.contains("__pctx.fontScale = 1.30f"));
        assert!(code.contains("DynamicColor.fromSeed(0xFF6750A4 as i32, __pctx.dark)"));
        assert!(code.contains("__pctx.dp(1024.0f)"));
        assert!(code.contains("ErrorBoundary.runSafe(__pctx, \"preview_HeroCard\""));
        assert!(!code.contains("setStatusBarColor"));
        assert!(!code.contains("setNavigationBarColor"));
    }

    #[test]
    fn pack_defaults_exported_false_and_respects_emit_report_and_minify() {
        let summary = mk_summary(
            vec!["android.app.Activity", "kora.core.KoraContext"],
            vec![mk_fn(
                "HeroCard",
                "i32",
                vec![
                    mk_attr("kora_component", 5, 1),
                    mk_attr_map("kora_preview", vec![("name", Val::Text("Hero Card".into()))], 6),
                ],
                vec![],
                vec![],
            )],
            vec![Val::Map(vec![("name".into(), Val::Text("Preview_HeroCard".into()))])],
        );

        let (pk_bytes, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), None);
        let patches = decode(&pk_bytes).unwrap().get_array("patches").unwrap().to_vec();
        assert_eq!(patches.len(), 5);
        assert_eq!(patches[2].get_str("kind"), Some("activity"));
        assert_eq!(patches[2].get_bool("exported"), Some(false));

        // Opt-in `preview-exported` + `emit-report-asset`.
        let opt_in = PluginOptions {
            preview_exported: true,
            emit_report_asset: true,
            ..PluginOptions::default()
        };
        let (pk2, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, opt_in, SdkCaps::default(), None);
        let p2 = decode(&pk2).unwrap().get_array("patches").unwrap().to_vec();
        assert_eq!(p2[2].get_bool("exported"), Some(true));
        assert!(p2.iter().any(|p| p.get_str("op") == Some("emit_asset") && p.get_str("path") == Some("kora_build_report_demo.kdl")));

        // `minify-kora` disables report resources and asset emission.
        let min_opts = PluginOptions {
            minify_kora: true,
            emit_report: true,
            emit_report_asset: true,
            ..PluginOptions::default()
        };
        let (pk_min, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, min_opts, SdkCaps::default(), None);
        let pmin = decode(&pk_min).unwrap().get_array("patches").unwrap().to_vec();
        assert_eq!(pmin.len(), 3); // preview entries only, zero reports!
    }

    #[test]
    fn frontend_supports_static_method_preview_and_compose_parity_off() {
        let mut static_prev = mk_fn(
            "SampleCard",
            "i32",
            vec![
                mk_attr("kora_component", 5, 1),
                mk_attr_map("kora_preview", vec![("name", Val::Text("Static Sample".into()))], 6),
            ],
            vec![],
            vec![],
        );
        if let Val::Map(ref mut m) = static_prev {
            for (k, v) in m.iter_mut() {
                if k == "is_static" {
                    *v = Val::Bool(true);
                }
            }
        }
        let summary = mk_summary(
            vec!["android.app.Activity", "kora.core.KoraContext"],
            vec![],
            vec![Val::Map(vec![
                ("name".into(), Val::Text("Showcase".into())),
                ("methods".into(), Val::Array(vec![static_prev])),
            ])],
        );
        let no_meta = PluginOptions {
            compose_parity: false,
            ..PluginOptions::default()
        };
        let (fe_bytes, _) = handle_phase(PHASE_FRONTEND, "Show", "Show.manda", Some("kora.demo"), &summary, &Val::Null, no_meta, SdkCaps::default(), None);
        let code = decode(&fe_bytes).unwrap().get_str("code").unwrap().to_string();
        assert!(code.contains("class Preview_Showcase_SampleCard extends Activity:"));
        assert!(code.contains("Showcase.SampleCard()"));
        assert!(!code.contains("__kora_Show_components"));

        // Lower skips add_decl debug metadata when compose_parity = false.
        let (lo_bytes, _) = handle_phase(PHASE_LOWER, "Show", "Show.manda", Some("kora.demo"), &summary, &Val::Null, no_meta, SdkCaps::default(), None);
        assert_eq!(lo_bytes, empty_map());
    }

    #[test]
    fn check_kora004_warns_when_error_boundaries_disabled_and_entrypoint_missing() {
        let summary = mk_summary(
            vec![],
            vec![
                mk_fn("safeFn", "void", vec![mk_attr("kora_error_boundary", 1, 1)], vec![], vec![]),
                mk_fn("hook", "i32", vec![mk_attr("kora_component", 10, 1)], vec![], vec![]),
            ],
            vec![],
        );
        let opts = PluginOptions {
            error_boundaries: false,
            ..PluginOptions::default()
        };
        let (_, diags) = handle_phase(PHASE_CHECK, "Eb", "Eb.manda", Some("kora.demo"), &summary, &Val::Null, opts, SdkCaps::default(), None);
        let k4: Vec<_> = diags
            .iter()
            .map(|b| decode(b).unwrap())
            .filter(|d| d.get_str("code") == Some("KORA004"))
            .collect();
        assert_eq!(k4.len(), 2);
        assert!(k4.iter().any(|d| d.get_array("quick_fixes").is_some()));
    }

    #[test]
    fn check_kora009_clean_when_request_focus_present_and_no_implicit_flag() {
        let clean_src = r#"
fn openKeyboard(v: EditText, imm: InputMethodManager):
    v.requestFocusFromTouch()
    imm.showSoftInput(v, 0)
"#;
        let summary = mk_summary(vec![], vec![], vec![]);
        let (_, diags) = handle_phase(PHASE_CHECK, "ImeOk", "ImeOk.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), Some(clean_src));
        assert!(!diags.iter().any(|b| decode(b).unwrap().get_str("code") == Some("KORA009")));
    }

    #[test]
    fn check_kora010_clean_when_defer_pop_present() {
        let clean_src = r#"
fn ok(ctx: KoraContext):
    ctx.pushParent(1)
    defer ctx.popParent()
    val x = 2
"#;
        let summary = mk_summary(vec![], vec![], vec![]);
        let (_, diags) = handle_phase(PHASE_CHECK, "DefOk", "DefOk.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), Some(clean_src));
        assert!(!diags.iter().any(|b| decode(b).unwrap().get_str("code") == Some("KORA010")));
    }

    #[test]
    fn check_kora011_skips_token_files() {
        let src = "val primary: i32 = 0xFF6750A4\n";
        let summary = mk_summary(vec![], vec![], vec![]);
        let (_, diags) = handle_phase(PHASE_CHECK, "Tokens", "src/tokens/color_scheme.manda", Some("kora.tokens"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), Some(src));
        assert!(!diags.iter().any(|b| decode(b).unwrap().get_str("code") == Some("KORA011")));
    }

    #[test]
    fn check_kora012_flags_get_default_display_and_system_ui_visibility() {
        let src = "fn old(wm: WindowManager, v: View):\n    val d = wm.getDefaultDisplay()\n    v.setSystemUiVisibility(0)\n";
        let summary = mk_summary(vec![], vec![], vec![]);
        let (_, diags) = handle_phase(PHASE_CHECK, "Old", "Old.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default(), Some(src));
        let k12_count = diags.iter().filter(|b| decode(b).unwrap().get_str("code") == Some("KORA012")).count();
        assert_eq!(k12_count, 2);
    }

    #[test]
    fn generated_symbols_table_contains_all_212_and_valid_md2_targets() {
        assert_eq!(symbols::KNOWN_SYMBOLS.len(), 212);
        for (md2, target) in symbols::MD2_TO_SYMBOL {
            assert!(symbols::is_known_symbol(target), "MD2 '{md2}' maps to unknown '{target}'");
        }
        assert!(symbols::COLOR_ROLES.len() >= 45);
        assert!(symbols::TYPE_ROLES.len() >= 30);
    }
}
