//! `kora` compiler plugin (WebAssembly Component Model).
//!
//! Full Kora MD3e retained-reactive compiler pipeline over MandaLang's WIT ABI:
//! - Phase 0 (`map-foreign`): `.kora` declarative single-file component templates -> pure retained
//!   `kora.core` GL-26 code + line/column source map (zero Compose `SlotTable`/`__composer`).
//! - Phase 1 (`frontend`): module component/preview metadata constants + launchable
//!   `Preview_<Fn>` Android `Activity` classes for `@kora_preview` + `@kora_component` functions.
//! - Phase 2 (`check`): static diagnostics `KORA001`–`KORA007` with LSP quick-fixes
//!   plus live `sdk-read` API capability verification.
//! - Phase 3 (`lower`): `@kora_error_boundary` safe mount/disposal guards via `wrap_fn_body`
//!   plus lowered metadata constants (`__kora_<mod>_lowered`, `__kora_<mod>_states`,
//!   `__kora_<mod>_draw`, `__kora_<mod>_measure`, `__kora_<mod>_hot`).
//! - Phase 4 (`pack`): `values/kora_preview_*.kdl`, `values/kora_report_*.kdl`, `meta-data`,
//!   and `<activity>` manifest entries emitted cleanly from live compiled counts.

mod cbor;
mod kora_dsl;

use cbor::{
    Val, cbor_kv_bool, cbor_kv_str, cbor_kv_uint, cbor_map, cbor_str, cbor_str_array, decode,
    empty_map, encode_diag, encode_diag_with_fix, write_head,
};
use kora_dsl::{is_known_symbol, is_md2_icon_ref, map_kora_file};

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

#[derive(Clone, Copy, Debug)]
struct PluginOptions {
    previews: bool,
    strict_tokens: bool,
    error_boundaries: bool,
}

impl Default for PluginOptions {
    fn default() -> Self {
        Self {
            previews: true,
            strict_tokens: true,
            error_boundaries: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SdkCaps {
    has_activity: Option<bool>,
    has_runtime_shader: Option<bool>,
    has_back_anim_callback: Option<bool>,
}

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
    cbor_str_array(&mut out, &["sdk-read", "manifest-emit", "res-emit"]);
    // len 6
    cbor_str(&mut out, "phases");
    cbor_str_array(&mut out, &["map-foreign", "frontend", "check", "lower", "pack"]);
    // len 7
    cbor_kv_uint(&mut out, "abi_ver", 1);
    cbor_kv_str(&mut out, "version", "1.0.0");
    // len 8
    cbor_str(&mut out, "provides");
    cbor_str_array(
        &mut out,
        &["kora-dsl", "kora-reactivity", "kora-diagnostics", "kora-previews"],
    );
    // len 9
    cbor_str(&mut out, "file_exts");
    cbor_str_array(&mut out, &[".kora"]);
    // len 11
    cbor_str(&mut out, "option_keys");
    cbor_str_array(&mut out, &["previews", "strict-tokens", "error-boundaries"]);
    out
}

fn handle_map_file(ext: &str, path: &str, content: &[u8], strict_tokens: bool) -> Result<Vec<u8>, String> {
    if !ext.eq_ignore_ascii_case(".kora") {
        return Ok(empty_map());
    }
    let text = std::str::from_utf8(content)
        .map_err(|e| format!("Invalid UTF-8 in .kora file '{}': {}", path, e))?;
    let res = map_kora_file(path, text, strict_tokens)?;
    Ok(res.to_cbor())
}

fn handle_phase(
    phase: u32,
    mod_name: &str,
    mod_path: &str,
    mod_pkg: Option<&str>,
    summary: &Val,
    req: &Val,
    opts: PluginOptions,
    sdk_caps: SdkCaps,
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
            run_check(mod_path, fns, types, imports, &component_names, opts, sdk_caps),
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

fn run_frontend(
    mod_name: &str,
    fns: &[Val],
    types: &[Val],
    imports: &[Val],
    opts: PluginOptions,
    sdk_caps: SdkCaps,
) -> Vec<u8> {
    let mut code = String::new();
    let mut comp_count = 0usize;
    let mut prev_count = 0usize;

    for f in fns {
        if has_attr(f, "kora_component") {
            comp_count += 1;
        }
        if has_attr(f, "kora_preview") {
            prev_count += 1;
        }
    }
    for td in types {
        for m in td.get_array("methods").unwrap_or(&[]) {
            if has_attr(m, "kora_component") {
                comp_count += 1;
            }
            if has_attr(m, "kora_preview") {
                prev_count += 1;
            }
        }
    }

    let safe_mod = sanitize(mod_name);
    if comp_count > 0 || prev_count > 0 {
        code.push_str(&format!(
            "const __kora_{safe_mod}_components: i32 = {comp_count}\nconst __kora_{safe_mod}_previews: i32 = {prev_count}\n"
        ));
    }

    let has_activity = imports
        .iter()
        .any(|im| matches!(im, Val::Text(s) if s == "Activity" || s.ends_with(".Activity")));
    let has_kora_activity = imports
        .iter()
        .any(|im| matches!(im, Val::Text(s) if s == "KoraActivity" || s.ends_with(".KoraActivity")));

    let sdk_allows_activity = sdk_caps.has_activity.unwrap_or(true);
    if opts.previews && sdk_allows_activity && (has_activity || has_kora_activity) {
        let base_cls = if has_activity { "Activity" } else { "KoraActivity" };
        for f in fns {
            if find_attr(f, "kora_preview").is_some() && has_attr(f, "kora_component") {
                let req_params = count_required_params(f);
                if req_params > 0 {
                    continue;
                }
                let fname = f.get_str("name").unwrap_or("Preview");
                let cls_name = format!("Preview_{}", sanitize(fname));
                if types.iter().any(|t| t.get_str("name") == Some(cls_name.as_str())) {
                    continue;
                }
                let ret_ty = f.get_str("return_type").unwrap_or("void");
                let has_node_pool = imports.iter().any(|im| {
                    matches!(im, Val::Text(s) if s == "NodePool" || s.ends_with(".NodePool") || s.contains("NodePool"))
                });
                let has_insets = imports.iter().any(|im| {
                    matches!(im, Val::Text(s) if s == "KoraInsets" || s.ends_with(".KoraInsets") || s.contains("KoraInsets"))
                });
                let has_layout = imports.iter().any(|im| {
                    matches!(im, Val::Text(s) if s == "KoraLayout" || s.ends_with(".KoraLayout") || s.contains("KoraLayout"))
                });
                let has_dynamic_color = imports.iter().any(|im| {
                    matches!(im, Val::Text(s) if s == "DynamicColor" || s.ends_with(".DynamicColor") || s.contains("DynamicColor"))
                });
                let mount_target = if has_layout && has_node_pool { "__pcenter" } else { "__pwrap" };
                let mount_block_inner = if ret_ty == "i32" || ret_ty == "NodeId" {
                    format!(
                        "        val __proot = {fname}()\n        if __proot >= 0 && __pctx.pool.parent[__proot] != {mount_target}:\n            __pctx.pool.appendChild({mount_target}, __proot)"
                    )
                } else {
                    format!(
                        "        {fname}()\n        if __pctx.rootId >= 0 && __pctx.pool.parent[__pctx.rootId] != {mount_target}:\n            __pctx.pool.appendChild({mount_target}, __pctx.rootId)"
                    )
                };
                let box_kind = if has_node_pool { "NodePool.NK_BOX" } else { "0" };
                let dynamic_color_stmt = if has_dynamic_color {
                    "        __pctx.setColors(DynamicColor.systemScheme(self, __pctx.dark))\n"
                } else {
                    ""
                };
                let (wrap_open, wrap_close, insets_stmt) = if has_layout && has_node_pool {
                    let ins = if has_insets {
                        "        KoraInsets.applySystemInsets(__phost, __pctx, __pwrap)\n"
                    } else {
                        "        __pctx.pool.setPadding(__pwrap, 0.0f, __pctx.dp(48.0f), 0.0f, __pctx.dp(24.0f))\n"
                    };
                    (
                        "        val __pcenter = KoraLayout.column(__pctx, 0.0f, 16.0f, NodePool.AL_CENTER, null)\n        __pctx.pool.setSize(__pcenter, -2.0f, -2.0f)\n        __pctx.pool.mainAlign[__pcenter] = NodePool.AL_CENTER\n        __pctx.pushParent(__pcenter)\n".to_string(),
                        "        __pctx.popParent()\n        __pctx.popParent()\n".to_string(),
                        ins.to_string(),
                    )
                } else {
                    let ins = if has_insets {
                        "        KoraInsets.applySystemInsets(__phost, __pctx, __pwrap)\n"
                    } else {
                        ""
                    };
                    (
                        "        val __ppad = __pctx.dp(16.0f)\n        __pctx.pool.setPadding(__pwrap, __ppad, __pctx.dp(48.0f), __ppad, __pctx.dp(24.0f))\n".to_string(),
                        "        __pctx.popParent()\n".to_string(),
                        ins.to_string(),
                    )
                };
                code.push_str(&format!(
                    r#"class {cls_name} extends {base_cls}:
    var __kora_ctx: KoraContext = null

    override fn onCreate(savedInstanceState: android.os.Bundle):
        super.onCreate(savedInstanceState)
        val __pwin = self.getWindow()
        if __pwin != null:
            __pwin.setDecorFitsSystemWindows(false)
            __pwin.setStatusBarColor(0)
            __pwin.setNavigationBarColor(0)
            __pwin.setStatusBarContrastEnforced(false)
            __pwin.setNavigationBarContrastEnforced(false)
        val __pctx = KoraContext(self)
        self.__kora_ctx = __pctx
{dynamic_color_stmt}        KoraContext.setActive(__pctx)
        val __phost = KoraHostView(self)
        __phost.bindContext(__pctx)
        val __pwrap = __pctx.pool.alloc({box_kind})
        __pctx.pool.setSize(__pwrap, -2.0f, -2.0f)
        __pctx.pool.bgColor[__pwrap] = __pctx.colors.background
        __pctx.pushParent(__pwrap)
{wrap_open}{mount_block_inner}
{wrap_close}        __phost.mountRoot(__pwrap)
        self.setContentView(__phost)
        try:
            if __pwin != null && __pwin.getDecorView() != null:
                val __pctrl = __pwin.getInsetsController()
                if __pctrl != null:
                    __pctrl.setSystemBarsAppearance(__pctx.dark ? 0 : 0x18, 0x18)
        catch __pe:
            pass
{insets_stmt}
    override fn onDestroy():
        if self.__kora_ctx != null:
            self.__kora_ctx.dispose()
            self.__kora_ctx = null
        super.onDestroy()
"#
                ));
            }
        }
    }

    if code.is_empty() {
        return empty_map();
    }
    let mut out = Vec::new();
    cbor_map(&mut out, 1);
    cbor_kv_str(&mut out, "code", &code);
    out
}

fn run_check(
    mod_path: &str,
    fns: &[Val],
    types: &[Val],
    imports: &[Val],
    component_names: &[String],
    opts: PluginOptions,
    sdk_caps: SdkCaps,
) -> Vec<Vec<u8>> {
    let mut diags = Vec::new();

    let has_log_import = imports.iter().any(|im| {
        matches!(im, Val::Text(s) if s == "Log" || s == "android.util.Log" || s.ends_with(".Log"))
    });

    // KORA003 & KORA004 on module imports.
    for im in imports {
        let Some(imp) = im.as_str() else { continue };
        if is_md2_icon_ref(imp) {
            diags.push(encode_diag(
                "warning",
                "KORA003",
                mod_path,
                1,
                1,
                &format!("Deprecated MD2 icon import '{}' detected", imp),
                Some("Migrate to `kora.gfx: Symbol` (Material Symbols Rounded)"),
            ));
        }
        if opts.strict_tokens {
            if imp.ends_with("RuntimeShader") {
                let sdk_note = match sdk_caps.has_runtime_shader {
                    Some(true) => " (present in compile SDK; guard at runtime for API 31/32)",
                    Some(false) => " (absent in active SDK stub)",
                    None => "",
                };
                diags.push(encode_diag(
                    "warning",
                    "KORA004",
                    mod_path,
                    1,
                    1,
                    &format!("Import 'RuntimeShader' requires Android 13+ (API 33) while minSdk is 31{}", sdk_note),
                    Some("Guard usage with `if api >= 33:` and provide a Canvas fallback"),
                ));
            } else if imp.ends_with("OnBackAnimationCallback") {
                let sdk_note = match sdk_caps.has_back_anim_callback {
                    Some(true) => " (present in compile SDK; guard at runtime for API 31–33)",
                    Some(false) => " (absent in active SDK stub)",
                    None => "",
                };
                diags.push(encode_diag(
                    "warning",
                    "KORA004",
                    mod_path,
                    1,
                    1,
                    &format!("Import 'OnBackAnimationCallback' requires Android 14+ (API 34) while minSdk is 31{}", sdk_note),
                    Some("Guard usage with `if api >= 34:` and provide a standard back fallback"),
                ));
            }
        }
    }

    // Check top-level functions.
    for f in fns {
        check_fn(mod_path, f, None, has_log_import, component_names, opts, &mut diags);
    }

    // Check type methods and attr annotations on types/fields.
    for td in types {
        let tname = td.get_str("name").unwrap_or("?");
        if !tname.starts_with("Preview_") {
            for m in td.get_array("methods").unwrap_or(&[]) {
                check_fn(mod_path, m, Some(tname), has_log_import, component_names, opts, &mut diags);
            }
        }
        if opts.strict_tokens {
            check_attrs_for_symbols(mod_path, td.get_array("attrs").unwrap_or(&[]), &mut diags);
            for fld in td.get_array("fields").unwrap_or(&[]) {
                check_attrs_for_symbols(mod_path, fld.get_array("attrs").unwrap_or(&[]), &mut diags);
            }
        }
    }

    diags
}

fn check_fn(
    mod_path: &str,
    f: &Val,
    owner: Option<&str>,
    has_log_import: bool,
    component_names: &[String],
    opts: PluginOptions,
    diags: &mut Vec<Vec<u8>>,
) {
    let fname = f.get_str("name").unwrap_or("?");
    let display_name = owner
        .map(|o| format!("{}.{}", o, fname))
        .unwrap_or_else(|| fname.to_string());
    let is_comp = has_attr(f, "kora_component");
    let calls = f.get_array("calls").unwrap_or(&[]);

    // KORA001: @kora_draw or @kora_measure calling Signal mutation (`set` / `toggle`).
    if let Some(draw_or_measure) = find_attr(f, "kora_draw").or_else(|| find_attr(f, "kora_measure")) {
        let attr_name = draw_or_measure.get_str("name").unwrap_or("kora_draw");
        let line = draw_or_measure.get_u64("line").unwrap_or(1);
        let col = draw_or_measure.get_u64("col").unwrap_or(1);
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if is_signal_mutation_call(callee) {
                diags.push(encode_diag(
                    "error",
                    "KORA001",
                    mod_path,
                    line,
                    col,
                    &format!(
                        "@{} function '{}' calls Signal mutation '{}' which can cause infinite render loops",
                        attr_name, display_name, callee
                    ),
                    Some("Move Signal writes out of @kora_draw/@kora_measure into event handlers or callbacks"),
                ));
            }
        }
    }

    // KORA002: @kora_preview missing @kora_component (with LSP quick-fix!) or having required params.
    if let Some(prev_attr) = find_attr(f, "kora_preview") {
        let line = prev_attr.get_u64("line").unwrap_or(1);
        let col = prev_attr.get_u64("col").unwrap_or(1);
        if !is_comp {
            diags.push(encode_diag_with_fix(
                "error",
                "KORA002",
                mod_path,
                line,
                col,
                &format!(
                    "@kora_preview function '{}' must also be annotated with @kora_component",
                    display_name
                ),
                Some("Add `@kora_component` above the function declaration"),
                Some(("Add @kora_component", line, col, line, col, "@kora_component\n")),
            ));
        }
        let req_params = count_required_params(f);
        if req_params > 0 {
            diags.push(encode_diag(
                "error",
                "KORA002",
                mod_path,
                line,
                col,
                &format!(
                    "@kora_preview function '{}' has {} required parameter(s); previews must take 0 required parameters",
                    display_name, req_params
                ),
                Some("Provide default values or wrap in a parameterless @kora_preview function"),
            ));
        }
    }

    // KORA003: Unknown Symbol.* (when strict-tokens enabled) & deprecated MD2 icons in calls/attrs.
    check_attrs_for_md2(mod_path, f.get_array("attrs").unwrap_or(&[]), diags);
    if opts.strict_tokens {
        check_attrs_for_symbols(mod_path, f.get_array("attrs").unwrap_or(&[]), diags);
    }
    let (base_line, base_col) = fn_line_col(f);
    for call in calls {
        let Some(callee) = call.as_str() else { continue };
        if is_md2_icon_ref(callee) {
            diags.push(encode_diag(
                "warning",
                "KORA003",
                mod_path,
                base_line,
                base_col,
                &format!("Deprecated MD2 icon reference '{}' in '{}'", callee, display_name),
                Some("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`"),
            ));
        } else if opts.strict_tokens && callee.starts_with("Symbol.") {
            let sym = callee.trim_start_matches("Symbol.");
            if !is_known_symbol(sym) {
                diags.push(encode_diag(
                    "warning",
                    "KORA003",
                    mod_path,
                    base_line,
                    base_col,
                    &format!("Unknown Material Symbols Rounded constant '{}' in '{}'", callee, display_name),
                    Some("Verify the icon constant exists in `kora.gfx.Symbol`"),
                ));
            }
        }
    }

    // KORA004: ErrorBoundary awareness + API 33/34 guard hints when strict-tokens enabled.
    if let Some(eb_attr) = find_attr(f, "kora_error_boundary") {
        if !opts.error_boundaries {
            let line = eb_attr.get_u64("line").unwrap_or(1);
            let col = eb_attr.get_u64("col").unwrap_or(1);
            diags.push(encode_diag(
                "warning",
                "KORA004",
                mod_path,
                line,
                col,
                &format!(
                    "@kora_error_boundary on '{}' has no effect because option `error-boundaries` is disabled",
                    display_name
                ),
                Some("Enable `error-boundaries = true` in `manda.kdl` or wrap body in `ErrorBoundary.runSafe`"),
            ));
        }
    } else if is_comp && matches!(fname, "hook" | "onBind" | "onAttach" | "pluginRoot" | "entryPoint") {
        let (line, col) = fn_line_col(f);
        diags.push(encode_diag(
            "warning",
            "KORA004",
            mod_path,
            line,
            col,
            &format!(
                "Plugin entrypoint component '{}' is missing @kora_error_boundary",
                display_name
            ),
            Some("Annotate plugin entrypoints with `@kora_error_boundary` or wrap with `ErrorBoundary.runSafe`"),
        ));
    }
    if opts.strict_tokens {
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if callee == "RuntimeShader" || callee.ends_with(".RuntimeShader") {
                diags.push(encode_diag(
                    "warning",
                    "KORA004",
                    mod_path,
                    base_line,
                    base_col,
                    &format!("'{}' in '{}' requires Android 13+ (API 33) while minSdk is 31", callee, display_name),
                    Some("Guard with `if api >= 33:` and provide a Canvas fallback"),
                ));
            } else if callee == "OnBackAnimationCallback" || callee.ends_with(".OnBackAnimationCallback") {
                diags.push(encode_diag(
                    "warning",
                    "KORA004",
                    mod_path,
                    base_line,
                    base_col,
                    &format!("'{}' in '{}' requires Android 14+ (API 34) while minSdk is 31", callee, display_name),
                    Some("Guard with `if api >= 34:` and provide a standard back fallback"),
                ));
            }
        }
    }

    // KORA005: @kora_frame_hot calling allocation-prone or blocking helpers.
    if let Some(hot_attr) = find_attr(f, "kora_frame_hot") {
        let line = hot_attr.get_u64("line").unwrap_or(1);
        let col = hot_attr.get_u64("col").unwrap_or(1);
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if is_frame_hot_hazard(callee, has_log_import) {
                diags.push(encode_diag(
                    "warning",
                    "KORA005",
                    mod_path,
                    line,
                    col,
                    &format!(
                        "@kora_frame_hot function '{}' invokes blocking/allocating helper '{}'",
                        display_name, callee
                    ),
                    Some("Avoid blocking I/O, GC hints, or logging inside @kora_frame_hot paths (120Hz budget is 8.33ms)"),
                ));
            }
        }
    }

    // KORA007: 120Hz render/measure/tick allocation & shader-churn lint under strict-tokens.
    if opts.strict_tokens {
        if let Some(perf_attr) = find_attr(f, "kora_draw")
            .or_else(|| find_attr(f, "kora_measure"))
            .or_else(|| find_attr(f, "kora_frame_hot"))
        {
            let attr_name = perf_attr.get_str("name").unwrap_or("kora_draw");
            let line = perf_attr.get_u64("line").unwrap_or(1);
            let col = perf_attr.get_u64("col").unwrap_or(1);
            for call in calls {
                let Some(callee) = call.as_str() else { continue };
                if is_render_alloc_hazard(callee) {
                    diags.push(encode_diag(
                        "warning",
                        "KORA007",
                        mod_path,
                        line,
                        col,
                        &format!(
                            "@{} function '{}' invokes allocation/churn helper '{}' on the 120Hz path",
                            attr_name, display_name, callee
                        ),
                        Some("Hoist Paint/Path/RectF/Shader/Typeface allocations into fields or cached helper methods"),
                    ));
                }
            }
        }
    }

    // KORA006: Non-component, non-exempt function calling a @kora_component directly.
    if !is_comp && !is_kora_call_exempt(f) {
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if component_names.iter().any(|cn| cn == callee) {
                diags.push(encode_diag(
                    "error",
                    "KORA006",
                    mod_path,
                    base_line,
                    base_col,
                    &format!(
                        "@kora_component function '{}' cannot be called directly from non-component function '{}'",
                        callee, display_name
                    ),
                    Some("Annotate the caller with `@kora_component` or accept a `ctx: KoraContext` parameter"),
                ));
            }
        }
    }
}

fn check_attrs_for_md2(mod_path: &str, attrs: &[Val], diags: &mut Vec<Vec<u8>>) {
    for attr in attrs {
        let line = attr.get_u64("line").unwrap_or(1);
        let col = attr.get_u64("col").unwrap_or(1);
        for item in attr.get_array("positional").unwrap_or(&[]) {
            if let Some(s) = attr_val_str(item)
                && is_md2_icon_ref(s)
            {
                diags.push(encode_diag(
                    "warning",
                    "KORA003",
                    mod_path,
                    line,
                    col,
                    &format!("Deprecated MD2 icon reference '{}' in attribute", s),
                    Some("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`"),
                ));
            }
        }
        if let Some(Val::Map(named)) = attr.get("named") {
            for (_, v) in named {
                if let Some(s) = attr_val_str(v)
                    && is_md2_icon_ref(s)
                {
                    diags.push(encode_diag(
                        "warning",
                        "KORA003",
                        mod_path,
                        line,
                        col,
                        &format!("Deprecated MD2 icon reference '{}' in attribute", s),
                        Some("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`"),
                    ));
                }
            }
        }
    }
}

fn check_attrs_for_symbols(mod_path: &str, attrs: &[Val], diags: &mut Vec<Vec<u8>>) {
    for attr in attrs {
        let line = attr.get_u64("line").unwrap_or(1);
        let col = attr.get_u64("col").unwrap_or(1);
        for item in attr.get_array("positional").unwrap_or(&[]) {
            if let Some(s) = attr_val_str(item)
                && s.starts_with("Symbol.")
                && !is_known_symbol(s)
            {
                diags.push(encode_diag(
                    "warning",
                    "KORA003",
                    mod_path,
                    line,
                    col,
                    &format!("Unknown Material Symbols Rounded constant '{}'", s),
                    Some("Verify the icon constant exists in `kora.gfx.Symbol`"),
                ));
            }
        }
        if let Some(Val::Map(named)) = attr.get("named") {
            for (k, v) in named {
                if let Some(s) = attr_val_str(v)
                    && ((k == "symbol" || k == "icon") || s.starts_with("Symbol."))
                    && !is_known_symbol(s)
                {
                    diags.push(encode_diag(
                        "warning",
                        "KORA003",
                        mod_path,
                        line,
                        col,
                        &format!("Unknown Material Symbols Rounded constant '{}'", s),
                        Some("Verify the icon constant exists in `kora.gfx.Symbol`"),
                    ));
                }
            }
        }
    }
}

fn run_lower(
    mod_name: &str,
    mod_pkg: Option<&str>,
    fns: &[Val],
    types: &[Val],
    imports: &[Val],
    opts: PluginOptions,
) -> Vec<u8> {
    let mut patches: Vec<Vec<u8>> = Vec::new();
    let has_kora_ctx = has_kora_context_in_scope(mod_pkg, imports, types);

    let mut state_count = 0usize;
    let mut lowered_count = 0usize;
    let mut draw_count = 0usize;
    let mut measure_count = 0usize;
    let mut hot_count = 0usize;

    for f in fns {
        if has_attr(f, "kora_state") {
            state_count += 1;
        }
        if has_attr(f, "kora_draw") {
            draw_count += 1;
        }
        if has_attr(f, "kora_measure") {
            measure_count += 1;
        }
        if has_attr(f, "kora_frame_hot") {
            hot_count += 1;
        }
        if opts.error_boundaries && has_kora_ctx && has_attr(f, "kora_error_boundary") {
            if let Some(p) = build_error_boundary_patch(f, None) {
                patches.push(p);
                lowered_count += 1;
            }
        }
    }

    for td in types {
        let tname = td.get_str("name").unwrap_or("");
        if has_attr(td, "kora_state") {
            state_count += 1;
        }
        for fld in td.get_array("fields").unwrap_or(&[]) {
            if has_attr(fld, "kora_state") {
                state_count += 1;
            }
        }
        if !tname.is_empty() && !tname.starts_with("Preview_") {
            for m in td.get_array("methods").unwrap_or(&[]) {
                if has_attr(m, "kora_state") {
                    state_count += 1;
                }
                if has_attr(m, "kora_draw") {
                    draw_count += 1;
                }
                if has_attr(m, "kora_measure") {
                    measure_count += 1;
                }
                if has_attr(m, "kora_frame_hot") {
                    hot_count += 1;
                }
                if opts.error_boundaries && has_kora_ctx && has_attr(m, "kora_error_boundary") {
                    if let Some(p) = build_error_boundary_patch(m, Some(tname)) {
                        patches.push(p);
                        lowered_count += 1;
                    }
                }
            }
        }
    }

    let safe_mod = sanitize(mod_name);
    if lowered_count > 0 || state_count > 0 || draw_count > 0 || measure_count > 0 || hot_count > 0 {
        let mut meta_src = String::new();
        if lowered_count > 0 {
            meta_src.push_str(&format!(
                "const __kora_{safe_mod}_lowered: i32 = {lowered_count}\n"
            ));
        }
        if state_count > 0 {
            meta_src.push_str(&format!(
                "const __kora_{safe_mod}_states: i32 = {state_count}\n"
            ));
        }
        if draw_count > 0 {
            meta_src.push_str(&format!(
                "const __kora_{safe_mod}_draw: i32 = {draw_count}\n"
            ));
        }
        if measure_count > 0 {
            meta_src.push_str(&format!(
                "const __kora_{safe_mod}_measure: i32 = {measure_count}\n"
            ));
        }
        if hot_count > 0 {
            meta_src.push_str(&format!(
                "const __kora_{safe_mod}_hot: i32 = {hot_count}\n"
            ));
        }
        let mut pd = Vec::new();
        cbor_map(&mut pd, 3);
        cbor_kv_str(&mut pd, "op", "add_decl");
        cbor_kv_str(&mut pd, "source", &meta_src);
        cbor_kv_uint(&mut pd, "origin_line", 1);
        patches.push(pd);
    }

    if patches.is_empty() {
        return empty_map();
    }
    let mut out = Vec::new();
    cbor_map(&mut out, 1);
    cbor_str(&mut out, "patches");
    write_head(&mut out, 4, patches.len() as u64);
    for p in patches {
        out.extend_from_slice(&p);
    }
    out
}

fn build_error_boundary_patch(f: &Val, owner: Option<&str>) -> Option<Vec<u8>> {
    let fname = f.get_str("name")?;
    if fname.is_empty() {
        return None;
    }
    let ret_ty = f.get_str("return_type").unwrap_or("void");
    let (prefix, suffix) = match ret_ty {
        "void" | "_" => (
            "val __kora_eb_ctx = KoraContext.active()\nif __kora_eb_ctx != null && __kora_eb_ctx.isDisposed:\n    return",
            "",
        ),
        "i32" | "NodeId" => (
            "val __kora_eb_ctx = KoraContext.active()\nif __kora_eb_ctx != null && __kora_eb_ctx.isDisposed:\n    return -1",
            "",
        ),
        _ => (
            "val __kora_eb_ctx = KoraContext.active()\nif __kora_eb_ctx != null && __kora_eb_ctx.isDisposed:\n    return null",
            "",
        ),
    };

    let mut p = Vec::new();
    cbor_map(&mut p, 4 + usize::from(owner.is_some()));
    cbor_kv_str(&mut p, "op", "wrap_fn_body");
    cbor_kv_str(&mut p, "fn_name", fname);
    if let Some(o) = owner {
        cbor_kv_str(&mut p, "owner_type", o);
    }
    cbor_kv_str(&mut p, "prefix", prefix);
    cbor_kv_str(&mut p, "suffix", suffix);
    Some(p)
}

fn run_pack(
    mod_name: &str,
    mod_pkg: Option<&str>,
    summary: &Val,
    fns: &[Val],
    types: &[Val],
    opts: PluginOptions,
) -> Vec<u8> {
    let mut patches: Vec<Vec<u8>> = Vec::new();
    let pkg = mod_pkg.unwrap_or("kora.app");
    let stats = collect_module_stats(fns, types);

    if opts.previews {
        for f in fns {
            let Some(prev) = find_attr(f, "kora_preview") else {
                continue;
            };
            let fname = f.get_str("name").unwrap_or("Preview");
            let act_cls = format!("Preview_{}", sanitize(fname));
            // Only emit res/ and manifest entries if the generated Activity class actually exists.
            if !types.iter().any(|t| t.get_str("name") == Some(act_cls.as_str())) {
                continue;
            }
            let label = prev
                .get("named")
                .and_then(|n| n.get_str("name"))
                .unwrap_or(fname);
            let safe_lower = sanitize(&fname.to_ascii_lowercase());

            let res_kdl = format!(
                "string \"kora_preview_{}\" \"{}\"\n",
                safe_lower,
                escape_kdl(label)
            );
            let mut pr = Vec::new();
            cbor_map(&mut pr, 3);
            cbor_kv_str(&mut pr, "op", "emit_resource_kdl");
            cbor_kv_str(&mut pr, "path", &format!("values/kora_preview_{}.kdl", safe_lower));
            cbor_kv_str(&mut pr, "content", &res_kdl);
            patches.push(pr);

            let mut pm = Vec::new();
            cbor_map(&mut pm, 5);
            cbor_kv_str(&mut pm, "op", "emit_manifest");
            cbor_kv_str(&mut pm, "kind", "meta-data");
            cbor_kv_str(&mut pm, "name", &format!("kora.preview.{}", fname));
            cbor_kv_str(&mut pm, "value", &format!("{}.{}::{}", pkg, mod_name, label));
            cbor_kv_bool(&mut pm, "exported", false);
            patches.push(pm);

            let act_fqcn = if let Some(mc) = summary.get_str("module_class") {
                format!("{}.{}${}", pkg, mc, act_cls)
            } else {
                format!("{}.{}", pkg, act_cls)
            };
            let mut pa = Vec::new();
            cbor_map(&mut pa, 6);
            cbor_kv_str(&mut pa, "op", "emit_manifest");
            cbor_kv_str(&mut pa, "kind", "activity");
            cbor_kv_str(&mut pa, "name", &act_fqcn);
            cbor_kv_bool(&mut pa, "exported", true);
            cbor_kv_bool(&mut pa, "launcher", false);
            cbor_kv_str(&mut pa, "label", &format!("Preview: {}", label));
            patches.push(pa);
        }
    }

    if stats.total() > 0 {
        let safe_mod = sanitize(&mod_name.to_ascii_lowercase());
        let report_val = format!(
            "c={} p={} eb={} st={} d={} m={} h={}",
            stats.components,
            stats.previews,
            stats.boundaries,
            stats.states,
            stats.draws,
            stats.measures,
            stats.hots
        );
        let res_kdl = format!(
            "string \"kora_report_{}\" \"{}\"\n",
            safe_mod,
            escape_kdl(&report_val)
        );
        let mut pr = Vec::new();
        cbor_map(&mut pr, 3);
        cbor_kv_str(&mut pr, "op", "emit_resource_kdl");
        cbor_kv_str(&mut pr, "path", &format!("values/kora_report_{}.kdl", safe_mod));
        cbor_kv_str(&mut pr, "content", &res_kdl);
        patches.push(pr);

        let mut pm = Vec::new();
        cbor_map(&mut pm, 5);
        cbor_kv_str(&mut pm, "op", "emit_manifest");
        cbor_kv_str(&mut pm, "kind", "meta-data");
        cbor_kv_str(&mut pm, "name", &format!("kora.module.{}", safe_mod));
        cbor_kv_str(&mut pm, "value", &report_val);
        cbor_kv_bool(&mut pm, "exported", false);
        patches.push(pm);
    }

    if patches.is_empty() {
        return empty_map();
    }
    let mut out = Vec::new();
    cbor_map(&mut out, 1);
    cbor_str(&mut out, "patches");
    write_head(&mut out, 4, patches.len() as u64);
    for p in patches {
        out.extend_from_slice(&p);
    }
    out
}

#[derive(Default)]
struct ModuleStats {
    components: usize,
    previews: usize,
    boundaries: usize,
    states: usize,
    draws: usize,
    measures: usize,
    hots: usize,
}

impl ModuleStats {
    fn total(&self) -> usize {
        self.components + self.previews + self.boundaries + self.states + self.draws + self.measures + self.hots
    }

    fn count_decl(&mut self, d: &Val) {
        if has_attr(d, "kora_component") {
            self.components += 1;
        }
        if has_attr(d, "kora_preview") {
            self.previews += 1;
        }
        if has_attr(d, "kora_error_boundary") {
            self.boundaries += 1;
        }
        if has_attr(d, "kora_state") {
            self.states += 1;
        }
        if has_attr(d, "kora_draw") {
            self.draws += 1;
        }
        if has_attr(d, "kora_measure") {
            self.measures += 1;
        }
        if has_attr(d, "kora_frame_hot") {
            self.hots += 1;
        }
    }
}

fn collect_module_stats(fns: &[Val], types: &[Val]) -> ModuleStats {
    let mut st = ModuleStats::default();
    for f in fns {
        st.count_decl(f);
    }
    for td in types {
        let tname = td.get_str("name").unwrap_or("");
        if has_attr(td, "kora_state") {
            st.states += 1;
        }
        for fld in td.get_array("fields").unwrap_or(&[]) {
            if has_attr(fld, "kora_state") {
                st.states += 1;
            }
        }
        if !tname.starts_with("Preview_") {
            for m in td.get_array("methods").unwrap_or(&[]) {
                st.count_decl(m);
            }
        }
    }
    st
}

fn collect_component_names(fns: &[Val], types: &[Val], req: &Val) -> Vec<String> {
    let mut names = Vec::new();
    let mut push_unique = |n: &str| {
        if !names.iter().any(|x: &String| x == n) {
            names.push(n.to_string());
        }
    };
    for f in fns {
        if has_attr(f, "kora_component")
            && let Some(n) = f.get_str("name")
        {
            push_unique(n);
        }
    }
    for td in types {
        for m in td.get_array("methods").unwrap_or(&[]) {
            if has_attr(m, "kora_component")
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

fn is_signal_mutation_call(callee: &str) -> bool {
    callee == "set"
        || callee == "toggle"
        || callee == "setValue"
        || callee.ends_with(".set")
        || callee.ends_with(".toggle")
        || callee.ends_with(".setValue")
}

fn is_frame_hot_hazard(callee: &str, has_log_import: bool) -> bool {
    matches!(
        callee,
        "sleep" | "Thread.sleep" | "File" | "java.io.File"
            | "HttpURLConnection" | "java.net.HttpURLConnection"
            | "gc" | "System.gc" | "Log.d"
    ) || callee.ends_with(".sleep")
        || callee.ends_with(".gc")
        || (has_log_import && callee == "d")
}

fn is_render_alloc_hazard(callee: &str) -> bool {
    matches!(
        callee,
        "Typeface.create"
            | "Bitmap.createBitmap"
            | "Pattern.compile"
            | "String.format"
            | "LinearGradient"
            | "RadialGradient"
            | "SweepGradient"
            | "Paint"
            | "Path"
            | "RectF"
            | "ArrayList"
            | "HashMap"
            | "split"
            | "toLowerCase"
            | "toUpperCase"
    ) || callee.ends_with(".createBitmap")
        || callee.ends_with(".Typeface.create")
        || callee.ends_with(".Pattern.compile")
        || callee.ends_with(".String.format")
        || callee.ends_with(".split")
        || callee.ends_with(".toLowerCase")
        || callee.ends_with(".toUpperCase")
        || callee.ends_with(".LinearGradient")
        || callee.ends_with(".RadialGradient")
        || callee.ends_with(".SweepGradient")
}

fn is_kora_call_exempt(f: &Val) -> bool {
    let fname = f.get_str("name").unwrap_or("");
    if matches!(fname, "main" | "onCreate" | "init") {
        return true;
    }
    const EXEMPT_PREFIXES: &[&str] = &[
        "build", "render", "mount", "create", "show", "preview", "on", "test", "main", "__",
    ];
    if EXEMPT_PREFIXES.iter().any(|p| fname.starts_with(p)) {
        return true;
    }
    f.get_array("params").unwrap_or(&[]).iter().any(|p| {
        let pname = p.get_str("name").unwrap_or("");
        let ptype = p.get_str("type").unwrap_or("");
        pname == "ctx" || pname == "context" || ptype == "KoraContext" || ptype.ends_with(".KoraContext")
    })
}

fn has_kora_context_in_scope(mod_pkg: Option<&str>, imports: &[Val], types: &[Val]) -> bool {
    if mod_pkg == Some("kora.core") {
        return true;
    }
    if types.iter().any(|t| t.get_str("name") == Some("KoraContext")) {
        return true;
    }
    imports.iter().any(|im| {
        matches!(im, Val::Text(s) if s == "KoraContext" || s.ends_with(".KoraContext") || s == "kora.core")
    })
}

fn count_required_params(f: &Val) -> usize {
    f.get_array("params")
        .unwrap_or(&[])
        .iter()
        .filter(|p| !p.get_bool("has_default").unwrap_or(false))
        .count()
}

fn fn_line_col(f: &Val) -> (u64, u64) {
    if let Some(first) = f.get_array("attrs").and_then(|a| a.first()) {
        return (
            first.get_u64("line").unwrap_or(1),
            first.get_u64("col").unwrap_or(1),
        );
    }
    (1, 1)
}

fn attr_val_str(v: &Val) -> Option<&str> {
    match v {
        Val::Text(s) => Some(s.as_str()),
        Val::Map(_) => v.get_str("ident"),
        _ => None,
    }
}

fn find_attr<'a>(decl: &'a Val, name: &str) -> Option<&'a Val> {
    decl.get_array("attrs")?
        .iter()
        .find(|a| a.get_str("name") == Some(name))
}

fn has_attr(decl: &Val, name: &str) -> bool {
    find_attr(decl, name).is_some()
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}

fn escape_kdl(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn read_bool_option(key: &str, default: bool) -> bool {
    host::query_option(key)
        .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no" | "off"))
        .unwrap_or(default)
}

#[cfg(target_arch = "wasm32")]
struct KoraPlugin;

#[cfg(target_arch = "wasm32")]
impl Guest for KoraPlugin {
    fn describe() -> Vec<u8> {
        describe_cbor()
    }

    fn map_file(ext: String, path: String, content: Vec<u8>) -> Result<Vec<u8>, String> {
        let strict_tokens = read_bool_option("strict-tokens", true);
        handle_map_file(&ext, &path, &content, strict_tokens)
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
        let opts = PluginOptions {
            previews: read_bool_option("previews", true),
            strict_tokens: read_bool_option("strict-tokens", true),
            error_boundaries: read_bool_option("error-boundaries", true),
        };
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
        let (resp, diags) = handle_phase(
            phase,
            &mod_name,
            &mod_path,
            mod_pkg.as_deref(),
            &summary,
            &req,
            opts,
            sdk_caps,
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

    fn mk_attr_named(name: &str, label: &str, line: u64) -> Val {
        Val::Map(vec![
            ("name".into(), Val::Text(name.into())),
            ("positional".into(), Val::Array(vec![])),
            (
                "named".into(),
                Val::Map(vec![("name".into(), Val::Text(label.into()))]),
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
            ("attrs".into(), Val::Array(attrs)),
            (
                "calls".into(),
                Val::Array(calls.into_iter().map(|c| Val::Text(c.into())).collect()),
            ),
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
            (
                "imports".into(),
                Val::Array(imports.into_iter().map(|s| Val::Text(s.into())).collect()),
            ),
            ("types".into(), Val::Array(types)),
            ("functions".into(), Val::Array(fns)),
        ])
    }

    #[test]
    fn describe_matches_contract() {
        let bytes = describe_cbor();
        let v = decode(&bytes).unwrap();
        assert_eq!(v.get_u64("abi_ver"), Some(1));
        assert_eq!(v.get_str("name"), Some("kora"));
        assert_eq!(v.get_str("version"), Some("1.0.0"));
        assert_eq!(v.get_array("phases").unwrap().len(), 5);
        assert_eq!(v.get_array("attrs").unwrap().len(), 7);
        assert_eq!(v.get_array("file_exts").unwrap()[0].as_str(), Some(".kora"));
        assert_eq!(v.get_array("option_keys").unwrap().len(), 3);
        assert_eq!(v.get_array("needs").unwrap().len(), 3);
        assert_eq!(v.get_array("provides").unwrap().len(), 4);
    }

    #[test]
    fn map_file_handles_ext_and_utf8() {
        let non_kora = handle_map_file(".txt", "readme.txt", b"hello", false).unwrap();
        assert_eq!(non_kora, empty_map());

        let bad_utf8 = handle_map_file(".kora", "bad.kora", &[0xFF, 0xFE], false);
        assert!(bad_utf8.is_err());

        let ok = handle_map_file(".KORA", "banner.kora", b"component Mini:\n    Text(\"Hi\")\n", false).unwrap();
        let v = decode(&ok).unwrap();
        assert!(v.get_str("code").unwrap().contains("fn Mini() -> i32:"));
        assert!(!v.get_array("mappings").unwrap().is_empty());
    }

    #[test]
    fn check_emits_kora001_through_kora007() {
        let summary = mk_summary(
            vec!["android.util.Log", "androidx.compose.material.icons.Icons.Default", "android.graphics.RuntimeShader"],
            vec![
                mk_fn("drawBad", "void", vec![mk_attr("kora_draw", 10, 1)], vec!["set", "toggle", "Paint", "split"], vec![]),
                mk_fn("previewBad", "i32", vec![mk_attr("kora_preview", 20, 1)], vec![], vec![("x", "i32", false)]),
                mk_fn("symBad", "void", vec![mk_attr("kora_component", 30, 1)], vec!["Symbol.DOES_NOT_EXIST", "RuntimeShader"], vec![]),
                mk_fn("entryPoint", "i32", vec![mk_attr("kora_component", 40, 1)], vec![], vec![]),
                mk_fn("hotBad", "void", vec![mk_attr("kora_frame_hot", 50, 1)], vec!["sleep", "File", "HttpURLConnection", "gc", "d", "LinearGradient"], vec![]),
                mk_fn("rawCaller", "void", vec![], vec!["RemoteComp", "symBad"], vec![]),
                mk_fn("buildSafe", "void", vec![], vec!["symBad"], vec![]),
                mk_fn("withCtx", "void", vec![], vec!["symBad"], vec![("ctx", "KoraContext", false)]),
            ],
            vec![],
        );
        let req = Val::Map(vec![(
            "peer_fn_attrs".into(),
            Val::Map(vec![(
                "RemoteComp".into(),
                Val::Array(vec![Val::Text("kora_component".into())]),
            )]),
        )]);
        let opts = PluginOptions {
            previews: true,
            strict_tokens: true,
            error_boundaries: true,
        };
        let sdk_caps = SdkCaps {
            has_activity: Some(true),
            has_runtime_shader: Some(true),
            has_back_anim_callback: Some(true),
        };
        let (_, diags) = handle_phase(PHASE_CHECK, "Demo", "Demo.manda", Some("kora.demo"), &summary, &req, opts, sdk_caps);
        let codes: Vec<(String, String)> = diags
            .iter()
            .map(|b| {
                let dv = decode(b).unwrap();
                (
                    dv.get_str("code").unwrap().to_string(),
                    dv.get_str("level").unwrap().to_string(),
                )
            })
            .collect();

        assert!(codes.contains(&("KORA001".into(), "error".into())), "missing KORA001: {:?}", codes);
        assert!(codes.contains(&("KORA002".into(), "error".into())), "missing KORA002: {:?}", codes);
        assert!(codes.contains(&("KORA003".into(), "warning".into())), "missing KORA003: {:?}", codes);
        assert!(codes.contains(&("KORA004".into(), "warning".into())), "missing KORA004: {:?}", codes);
        assert!(codes.contains(&("KORA005".into(), "warning".into())), "missing KORA005: {:?}", codes);
        assert!(codes.contains(&("KORA006".into(), "error".into())), "missing KORA006: {:?}", codes);
        assert!(codes.contains(&("KORA007".into(), "warning".into())), "missing KORA007: {:?}", codes);

        // Verify KORA002 quick-fix and KORA006 exemptions.
        let k2_fix = diags.iter().map(|b| decode(b).unwrap()).find(|d| {
            d.get_str("code") == Some("KORA002") && d.get_array("quick_fixes").is_some()
        });
        assert!(k2_fix.is_some());
        let k6_msgs: Vec<String> = diags
            .iter()
            .map(|b| decode(b).unwrap())
            .filter(|d| d.get_str("code") == Some("KORA006"))
            .map(|d| d.get_str("message").unwrap().to_string())
            .collect();
        assert_eq!(k6_msgs.len(), 2); // RemoteComp + symBad from rawCaller only!
        assert!(k6_msgs.iter().all(|m| m.contains("rawCaller")));
    }

    #[test]
    fn frontend_lower_and_pack_behave_per_options() {
        let summary = mk_summary(
            vec!["android.app.Activity", "kora.core.KoraContext"],
            vec![mk_fn(
                "HeroCard",
                "i32",
                vec![
                    mk_attr("kora_component", 5, 1),
                    mk_attr_named("kora_preview", "Hero Card", 6),
                    mk_attr("kora_error_boundary", 7, 1),
                ],
                vec![],
                vec![],
            )],
            vec![],
        );

        let (fe_bytes, _) = handle_phase(PHASE_FRONTEND, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default());
        let fe = decode(&fe_bytes).unwrap();
        let code = fe.get_str("code").unwrap();
        assert!(code.contains("const __kora_Demo_components: i32 = 1"));
        assert!(code.contains("const __kora_Demo_previews: i32 = 1"));
        assert!(code.contains("class Preview_HeroCard extends Activity:"));
        assert!(code.contains("KoraHostView"));
        assert!(code.contains("onDestroy"));

        // Frontend skips Preview_* if SDK lacks android/app/Activity.
        let no_act_sdk = SdkCaps { has_activity: Some(false), ..SdkCaps::default() };
        let (fe_no_act, _) = handle_phase(PHASE_FRONTEND, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), no_act_sdk);
        assert!(!decode(&fe_no_act).unwrap().get_str("code").unwrap().contains("class Preview_HeroCard"));

        let (lo_bytes, _) = handle_phase(PHASE_LOWER, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default());
        let lo = decode(&lo_bytes).unwrap();
        let patches = lo.get_array("patches").unwrap();
        assert!(patches.iter().any(|p| p.get_str("op") == Some("wrap_fn_body")));
        assert!(patches.iter().any(|p| p.get_str("op") == Some("add_decl")));

        // Pack still emits module report resource + meta-data even without Preview_HeroCard in `types`.
        let (pk_report, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary, &Val::Null, PluginOptions::default(), SdkCaps::default());
        let pkr = decode(&pk_report).unwrap();
        assert_eq!(pkr.get_array("patches").unwrap().len(), 2);
        assert_eq!(pkr.get_array("patches").unwrap()[0].get_str("path"), Some("values/kora_report_demo.kdl"));

        // Pack emits preview res/ + meta-data + activity + module report res/ + meta-data when Preview_HeroCard exists.
        let summary_with_preview = mk_summary(
            vec!["android.app.Activity", "kora.core.KoraContext"],
            vec![mk_fn(
                "HeroCard",
                "i32",
                vec![
                    mk_attr("kora_component", 5, 1),
                    mk_attr_named("kora_preview", "Hero Card", 6),
                ],
                vec![],
                vec![],
            )],
            vec![Val::Map(vec![("name".into(), Val::Text("Preview_HeroCard".into()))])],
        );
        let (pk_bytes, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary_with_preview, &Val::Null, PluginOptions::default(), SdkCaps::default());
        let pk = decode(&pk_bytes).unwrap();
        let p_ops = pk.get_array("patches").unwrap();
        assert_eq!(p_ops.len(), 5);
        assert_eq!(p_ops[0].get_str("op"), Some("emit_resource_kdl"));
        assert_eq!(p_ops[1].get_str("op"), Some("emit_manifest"));
        assert_eq!(p_ops[2].get_str("op"), Some("emit_manifest"));
        assert_eq!(p_ops[3].get_str("path"), Some("values/kora_report_demo.kdl"));
        assert_eq!(p_ops[4].get_str("name"), Some("kora.module.demo"));

        // Pack skips preview entries (keeps module report) when `previews = false`.
        let no_prev = PluginOptions { previews: false, ..PluginOptions::default() };
        let (pk_off, _) = handle_phase(PHASE_PACK, "Demo", "Demo.manda", Some("kora.demo"), &summary_with_preview, &Val::Null, no_prev, SdkCaps::default());
        assert_eq!(decode(&pk_off).unwrap().get_array("patches").unwrap().len(), 2);
    }
}
