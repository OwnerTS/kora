//! Concrete KORA001–KORA012 diagnostic rules with receiver awareness & LSP quick-fixes.

use std::collections::BTreeSet;

use crate::cbor::{DiagBuilder, QuickFix, Val};
use crate::checks::SdkCaps;
use crate::dsl::lexer::{extract_hex_colors, extract_symbol_refs, strip_comment};
use crate::fuzzy::{nearest_color_token, suggest_symbol};
use crate::options::PluginOptions;
use crate::symbols::{KNOWN_SYMBOLS, is_known_symbol, is_md2_icon_ref, lookup_md2_replacement};

/// Non-Signal receivers whose `.set(...)` / `.toggle(...)` must NOT trigger KORA001.
const NON_SIGNAL_SET_RECEIVERS: &[&str] = &[
    "HashMap", "Map", "IntObjMap", "Paint", "TextPaint", "RectF", "Rect", "Matrix",
    "Path", "IntList", "ArrayList", "Color", "Bundle", "Intent", "Preferences",
    "SharedPreferences", "System", "Math", "Canvas", "Bitmap", "Shader", "Calendar",
    "pool", "__pool", "map", "list", "rect", "paint", "bgPaint", "fgPaint", "fillPaint",
    "strokePaint", "textPaint", "shadowPaint", "borderPaint", "path", "matrix", "dst",
    "src", "bounds", "tmpRect", "drawRect", "clipRect", "outRect", "shadowRect", "insets", "flags",
];

pub fn has_api_guard_33(src: &str) -> bool {
    src.contains("api >= 33")
        || src.contains("api>=33")
        || src.contains("SDK_INT >= 33")
        || src.contains("SDK_INT>=33")
}

pub fn has_api_guard_34(src: &str) -> bool {
    src.contains("api >= 34")
        || src.contains("api>=34")
        || src.contains("SDK_INT >= 34")
        || src.contains("SDK_INT>=34")
}

#[allow(clippy::too_many_arguments)]
pub fn check_import(
    mod_path: &str,
    imp: &str,
    opts: PluginOptions,
    sdk_caps: SdkCaps,
    has_g33: bool,
    has_g34: bool,
    seen_api: &mut BTreeSet<&'static str>,
    diags: &mut Vec<Vec<u8>>,
) {
    if is_md2_icon_ref(imp) {
        let b = DiagBuilder::new(
            "warning",
            "KORA003",
            mod_path,
            1,
            1,
            format!("Deprecated MD2 icon import '{}'", imp),
        )
        .span_len(imp.len())
        .help("Migrate to `kora.gfx: Symbol` (Material Symbols Rounded)");
        diags.push(b.encode());
    }
    if opts.strict_tokens {
        if imp.ends_with("RuntimeShader") && !has_g33 && seen_api.insert("api33") {
            let note = match sdk_caps.has_runtime_shader {
                Some(true) => " (present in compile SDK; guard at runtime for API 31/32)",
                Some(false) => " (absent in active SDK stub)",
                None => "",
            };
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA004",
                    mod_path,
                    1,
                    1,
                    format!("'RuntimeShader' requires Android 13+ (API 33) while minSdk is 31{note}"),
                )
                .help("Guard usage with `if api >= 33:` and provide a Canvas fallback")
                .encode(),
            );
        } else if imp.ends_with("OnBackAnimationCallback") && !has_g34 && seen_api.insert("api34") {
            let note = match sdk_caps.has_back_anim_callback {
                Some(true) => " (present in compile SDK; guard at runtime for API 31–33)",
                Some(false) => " (absent in active SDK stub)",
                None => "",
            };
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA004",
                    mod_path,
                    1,
                    1,
                    format!("'OnBackAnimationCallback' requires Android 14+ (API 34) while minSdk is 31{note}"),
                )
                .help("Guard usage with `if api >= 34:` and provide a standard back fallback")
                .encode(),
            );
        } else if imp.ends_with("OnBackInvokedCallback") && !has_g33 && seen_api.insert("back33") {
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA004",
                    mod_path,
                    1,
                    1,
                    "'OnBackInvokedCallback' requires Android 13+ (API 33) while minSdk is 31",
                )
                .help("Guard registration with `if api >= 33:` before calling `getOnBackInvokedDispatcher()`")
                .encode(),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn check_fn(
    mod_path: &str,
    f: &Val,
    owner: Option<&str>,
    has_log_import: bool,
    has_source: bool,
    component_names: &[String],
    opts: PluginOptions,
    has_g33: bool,
    has_g34: bool,
    seen_api: &mut BTreeSet<&'static str>,
    diags: &mut Vec<Vec<u8>>,
) {
    let fname = f.get_str("name").unwrap_or("?");
    let display = owner
        .map(|o| format!("{o}.{fname}"))
        .unwrap_or_else(|| fname.to_string());
    let is_comp = has_attr(f, "kora_component");
    let calls = f.get_array("calls").unwrap_or(&[]);
    let qcalls = f.get_array("qualified_calls").unwrap_or(&[]);
    let fn_has_api_if = f.get_bool("has_api_if").unwrap_or(false);
    let fn_has_defer = f.get_bool("has_defer");
    let eff_g33 = has_g33 || fn_has_api_if;
    let eff_g34 = has_g34 || fn_has_api_if;
    let (base_line, base_col) = fn_line_col(f);

    // KORA001: @kora_draw / @kora_measure calling Signal mutation.
    // Uses `manda 27d2b4` `qualified_calls` when available so Paint.set/RectF.set/HashMap.set never false-positive!
    if let Some(attr) = find_attr(f, "kora_draw").or_else(|| find_attr(f, "kora_measure")) {
        let attr_name = attr.get_str("name").unwrap_or("kora_draw");
        let line = attr.get_u64("line").unwrap_or(base_line);
        let col = attr.get_u64("col").unwrap_or(base_col);
        let mut emitted_q = false;
        if !qcalls.is_empty() {
            for call in qcalls {
                let Some(callee) = call.as_str() else { continue };
                if is_signal_mutation_call(callee) && !is_non_signal_set_call(callee) {
                    emitted_q = true;
                    diags.push(
                        DiagBuilder::new(
                            "error",
                            "KORA001",
                            mod_path,
                            line,
                            col,
                            format!(
                                "@{attr_name} function '{display}' calls Signal mutation '{callee}' which can cause infinite render loops"
                            ),
                        )
                        .help("Move Signal writes out of @kora_draw/@kora_measure into event handlers or callbacks")
                        .encode(),
                    );
                }
            }
        }
        if !emitted_q {
            for call in calls {
                let Some(callee) = call.as_str() else { continue };
                if is_signal_mutation_call(callee) && !is_non_signal_set_call(callee) {
                    // Bare `set` from host summaries has its receiver stripped when `qualified_calls` is absent.
                    if callee == "set" {
                        continue;
                    }
                    // If `qualified_calls` is present, only warn for non-receiver-filtered mutations here.
                    if !qcalls.is_empty() && !has_source {
                        continue;
                    }
                    diags.push(
                        DiagBuilder::new(
                            "error",
                            "KORA001",
                            mod_path,
                            line,
                            col,
                            format!(
                                "@{attr_name} function '{display}' calls Signal mutation '{callee}' which can cause infinite render loops"
                            ),
                        )
                        .help("Move Signal writes out of @kora_draw/@kora_measure into event handlers or callbacks")
                        .encode(),
                    );
                }
            }
        }
    }

    // KORA002: @kora_preview missing @kora_component or having required params.
    if let Some(prev_attr) = find_attr(f, "kora_preview") {
        let line = prev_attr.get_u64("line").unwrap_or(1);
        let col = prev_attr.get_u64("col").unwrap_or(1);
        if !is_comp {
            diags.push(
                DiagBuilder::new(
                    "error",
                    "KORA002",
                    mod_path,
                    line,
                    col,
                    format!("@kora_preview function '{display}' must also be annotated with @kora_component"),
                )
                .help("Add `@kora_component` above the function declaration")
                .fix(QuickFix::insert_at("Add @kora_component", line, col, "@kora_component\n"))
                .encode(),
            );
        }
        let req_params = count_required_params(f);
        if req_params > 0 {
            let wrapper_snippet = format!(
                "\n@kora_component\n@kora_preview(name = \"{fname}\")\nfn {fname}Preview() -> i32:\n    return {fname}(/* defaults */)\n"
            );
            diags.push(
                DiagBuilder::new(
                    "error",
                    "KORA002",
                    mod_path,
                    line,
                    col,
                    format!(
                        "@kora_preview function '{display}' has {req_params} required parameter(s); previews must take 0 required parameters"
                    ),
                )
                .help("Provide default values or add a parameterless @kora_preview wrapper")
                .fix(QuickFix::insert_at(
                    format!("Generate {fname}Preview wrapper"),
                    line,
                    1,
                    wrapper_snippet,
                ))
                .encode(),
            );
        }
    }

    // KORA003: attrs & calls (MD2 + unknown Symbol.* with fuzzy quick-fixes).
    check_attrs_for_md2(mod_path, f.get_array("attrs").unwrap_or(&[]), diags);
    if opts.strict_tokens {
        check_attrs_for_symbols(mod_path, f.get_array("attrs").unwrap_or(&[]), diags);
    }
    for call in calls {
        let Some(callee) = call.as_str() else { continue };
        if is_md2_icon_ref(callee) {
            let mut b = DiagBuilder::new(
                "warning",
                "KORA003",
                mod_path,
                base_line,
                base_col,
                format!("Deprecated MD2 icon reference '{callee}' in '{display}'"),
            )
            .help("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`");
            if let Some(rep) = lookup_md2_replacement(callee) {
                b = b.fix(QuickFix::replace(
                    format!("Replace with Symbol.{rep}"),
                    base_line,
                    base_col,
                    base_line,
                    base_col.saturating_add(callee.len() as u64),
                    format!("Symbol.{rep}"),
                ));
            }
            diags.push(b.encode());
        } else if opts.strict_tokens && callee.starts_with("Symbol.") {
            let sym = callee.trim_start_matches("Symbol.");
            if !is_known_symbol(sym) {
                let sugs = suggest_symbol(sym, KNOWN_SYMBOLS, 2);
                let mut b = DiagBuilder::new(
                    "warning",
                    "KORA003",
                    mod_path,
                    base_line,
                    base_col,
                    format!("Unknown Material Symbols Rounded constant '{callee}' in '{display}'"),
                )
                .help(if sugs.is_empty() {
                    "Verify the icon constant exists in `kora.gfx.Symbol`".to_string()
                } else {
                    format!("Did you mean `Symbol.{}`?", sugs[0])
                });
                for s in sugs {
                    b = b.fix(QuickFix::replace(
                        format!("Replace with Symbol.{s}"),
                        base_line,
                        base_col,
                        base_line,
                        base_col.saturating_add(callee.len() as u64),
                        format!("Symbol.{s}"),
                    ));
                }
                diags.push(b.encode());
            }
        }
    }

    // KORA004: ErrorBoundary awareness + deduplicated API 33/34 checks.
    if let Some(eb_attr) = find_attr(f, "kora_error_boundary") {
        if !opts.error_boundaries {
            let line = eb_attr.get_u64("line").unwrap_or(1);
            let col = eb_attr.get_u64("col").unwrap_or(1);
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA004",
                    mod_path,
                    line,
                    col,
                    format!(
                        "@kora_error_boundary on '{display}' has no effect because `error-boundaries` is disabled"
                    ),
                )
                .help("Enable `error-boundaries #true` in `manda.kdl` or wrap body in `ErrorBoundary.runSafe`")
                .encode(),
            );
        }
    } else if is_comp && matches!(fname, "hook" | "onBind" | "onAttach" | "pluginRoot" | "entryPoint") {
        diags.push(
            DiagBuilder::new(
                "warning",
                "KORA004",
                mod_path,
                base_line,
                base_col,
                format!("Plugin entrypoint component '{display}' is missing @kora_error_boundary"),
            )
            .help("Annotate plugin entrypoints with `@kora_error_boundary`")
            .fix(QuickFix::insert_at(
                "Add @kora_error_boundary",
                base_line,
                base_col,
                "@kora_error_boundary\n",
            ))
            .encode(),
        );
    }
    if opts.strict_tokens {
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if (callee == "RuntimeShader" || callee.ends_with(".RuntimeShader"))
                && !eff_g33
                && seen_api.insert("api33")
            {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA004",
                        mod_path,
                        base_line,
                        base_col,
                        format!("'{callee}' in '{display}' requires Android 13+ (API 33) while minSdk is 31"),
                    )
                    .help("Guard with `if api >= 33:` and provide a Canvas fallback")
                    .encode(),
                );
            } else if (callee == "OnBackAnimationCallback" || callee.ends_with(".OnBackAnimationCallback"))
                && !eff_g34
                && seen_api.insert("api34")
            {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA004",
                        mod_path,
                        base_line,
                        base_col,
                        format!("'{callee}' in '{display}' requires Android 14+ (API 34) while minSdk is 31"),
                    )
                    .help("Guard with `if api >= 34:` and provide a standard back fallback")
                    .encode(),
                );
            }
        }
    }

    // KORA005: @kora_frame_hot hazards (uses `qualified_calls` when present!).
    if let Some(hot_attr) = find_attr(f, "kora_frame_hot") {
        let line = hot_attr.get_u64("line").unwrap_or(base_line);
        let col = hot_attr.get_u64("col").unwrap_or(base_col);
        let mut seen_hot = BTreeSet::new();
        for call in qcalls.iter().chain(calls.iter()) {
            let Some(callee) = call.as_str() else { continue };
            if is_frame_hot_hazard(callee, has_log_import) && seen_hot.insert(callee) {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA005",
                        mod_path,
                        line,
                        col,
                        format!("@kora_frame_hot function '{display}' invokes blocking/allocating helper '{callee}'"),
                    )
                    .help("Avoid blocking I/O, bitmap decode, saveLayer, locks, or logging inside 120Hz frame-hot paths (8.33ms budget)")
                    .encode(),
                );
            }
        }
    }

    // KORA010 (summary-level via `manda 27d2b4` `has_defer`): unbalanced `pushParent`/`beginMount` without `defer`.
    if !has_source && fn_has_defer == Some(false) {
        let pushes = calls.iter().filter_map(Val::as_str).any(|c| c == "pushParent" || c == "beginMount");
        if pushes {
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA010",
                    mod_path,
                    base_line,
                    base_col,
                    format!("'{display}' calls `pushParent`/`beginMount` without a `defer` cleanup in the function"),
                )
                .help("Pair `pushParent(id)` with `defer ctx.popParent()` (or `beginMount`/`defer endMount()`) so exceptions cannot corrupt the parent stack")
                .encode(),
            );
        }
    }

    // KORA007: 120Hz allocation & shader churn under strict-tokens.
    if opts.strict_tokens
        && let Some(perf_attr) = find_attr(f, "kora_draw")
            .or_else(|| find_attr(f, "kora_measure"))
            .or_else(|| find_attr(f, "kora_frame_hot"))
    {
        let attr_name = perf_attr.get_str("name").unwrap_or("kora_draw");
        let line = perf_attr.get_u64("line").unwrap_or(1);
        let col = perf_attr.get_u64("col").unwrap_or(1);
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if is_render_alloc_hazard(callee) {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA007",
                        mod_path,
                        line,
                        col,
                        format!("@{attr_name} function '{display}' allocates/churns via '{callee}' on the 120Hz path"),
                    )
                    .help("Hoist Paint/Path/RectF/Matrix/StringBuilder/Shader allocations into reusable delegate fields")
                    .encode(),
                );
            }
        }
    }

    // KORA006: Non-component, non-exempt function calling a @kora_component directly.
    if !is_comp && !is_kora_call_exempt(f, owner) {
        for call in calls {
            let Some(callee) = call.as_str() else { continue };
            if component_names.iter().any(|cn| cn == callee) {
                diags.push(
                    DiagBuilder::new(
                        "error",
                        "KORA006",
                        mod_path,
                        base_line,
                        base_col,
                        format!(
                            "@kora_component function '{callee}' cannot be called directly from non-component function '{display}'"
                        ),
                    )
                    .help("Annotate the caller with `@kora_component` or accept a `ctx: KoraContext` parameter")
                    .fix(QuickFix::insert_at(
                        "Add @kora_component",
                        base_line,
                        base_col,
                        "@kora_component\n",
                    ))
                    .encode(),
                );
            }
        }
    }
}

/// Source-level enrichment pass (runs when `read_project_file` succeeds under `fs-read`).
pub fn check_source_text(
    mod_path: &str,
    src: &str,
    in_tokens_pkg: bool,
    opts: PluginOptions,
    diags: &mut Vec<Vec<u8>>,
) {
    let lines: Vec<&str> = src.lines().collect();
    let mut in_draw_or_measure = false;
    let mut pending_draw_attr = false;
    let mut fn_indent = 0usize;
    let mut has_focus_request = false;
    let mut saw_ripple_alloc = 0usize;

    for (idx, raw) in lines.iter().enumerate() {
        let ln = (idx + 1) as u64;
        let code = strip_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = raw.bytes().take_while(|b| *b == b' ').count();
        let col = (indent + 1) as u64;

        if trimmed.starts_with("@kora_draw") || trimmed.starts_with("@kora_measure") {
            pending_draw_attr = true;
        } else if trimmed.starts_with("fn ") || trimmed.starts_with("override fn ") || trimmed.starts_with("static fn ") {
            if pending_draw_attr {
                in_draw_or_measure = true;
                fn_indent = indent;
                pending_draw_attr = false;
            } else if indent <= fn_indent {
                in_draw_or_measure = false;
            }
        } else if in_draw_or_measure && indent <= fn_indent && !trimmed.starts_with('@') {
            in_draw_or_measure = false;
        }

        // KORA001 (receiver-accurate Signal write inside @kora_draw/@kora_measure).
        if in_draw_or_measure && let Some(recv) = find_suspect_signal_set(trimmed) {
            diags.push(
                DiagBuilder::new(
                    "error",
                    "KORA001",
                    mod_path,
                    ln,
                    col,
                    format!("Potential Signal write '{recv}.set(...)' inside @kora_draw/@kora_measure"),
                )
                .span_len(recv.len() + 4)
                .help("Move Signal mutations into event callbacks instead of draw/measure")
                .encode(),
            );
        }

        // KORA003: Live Symbol.* check inside `.manda` source files!
        if opts.strict_tokens {
            for (sym, offset) in extract_symbol_refs(trimmed) {
                if !is_known_symbol(&sym) {
                    let scol = col.saturating_add(offset as u64);
                    let send = scol.saturating_add(("Symbol.".len() + sym.len()) as u64);
                    let sugs = suggest_symbol(&sym, KNOWN_SYMBOLS, 2);
                    let mut b = DiagBuilder::new(
                        "warning",
                        "KORA003",
                        mod_path,
                        ln,
                        scol,
                        format!("Unknown Material Symbols Rounded constant 'Symbol.{sym}'"),
                    )
                    .end_col(send)
                    .help(if sugs.is_empty() {
                        "Verify constant exists in `src/gfx/symbol_ids.manda`".to_string()
                    } else {
                        format!("Did you mean `Symbol.{}`?", sugs[0])
                    });
                    for s in sugs {
                        b = b.fix(QuickFix::replace(
                            format!("Replace with Symbol.{s}"),
                            ln,
                            scol,
                            ln,
                            send,
                            format!("Symbol.{s}"),
                        ));
                    }
                    diags.push(b.encode());
                }
            }
        }

        // KORA008: Ripple overuse check.
        if opts.strict_ripples && trimmed.contains("RippleState(") {
            saw_ripple_alloc += 1;
            if saw_ripple_alloc > 6 {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA008",
                        mod_path,
                        ln,
                        col,
                        "High ripple instance density in module (>6 RippleState allocations)",
                    )
                    .help("Share ripple states or disable ripples on static/non-interactive surfaces")
                    .encode(),
                );
                saw_ripple_alloc = 0;
            }
        }

        // KORA009: IME / focus lint.
        if opts.strict_ime {
            if trimmed.contains("requestFocus(") || trimmed.contains("requestFocusFromTouch(") {
                has_focus_request = true;
            }
            if trimmed.contains("showSoftInput(") {
                if !has_focus_request {
                    diags.push(
                        DiagBuilder::new(
                            "warning",
                            "KORA009",
                            mod_path,
                            ln,
                            col,
                            "`showSoftInput` called without a prior `requestFocus()` / `requestFocusFromTouch()`",
                        )
                        .help("Use `KoraHostView.requestImeForView(view)` to guard window focus, layout readiness, and API 31+ WindowInsetsController")
                        .encode(),
                    );
                }
                if trimmed.contains("SHOW_IMPLICIT") {
                    let pos = trimmed.find("SHOW_IMPLICIT").unwrap_or(0);
                    let scol = col.saturating_add(pos as u64);
                    diags.push(
                        DiagBuilder::new(
                            "warning",
                            "KORA009",
                            mod_path,
                            ln,
                            scol,
                            "`InputMethodManager.SHOW_IMPLICIT` often fails on first tap; prefer flag `0` or `WindowInsetsController.show(ime())`",
                        )
                        .span_len("SHOW_IMPLICIT".len())
                        .fix(QuickFix::replace(
                            "Replace SHOW_IMPLICIT with 0",
                            ln,
                            scol,
                            ln,
                            scol + "SHOW_IMPLICIT".len() as u64,
                            "0",
                        ))
                        .encode(),
                    );
                }
            }
            if trimmed.contains("clearFocus()") && (in_draw_or_measure || trimmed.contains("onLayout") || trimmed.contains("syncIslandViews")) {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA009",
                        mod_path,
                        ln,
                        col,
                        "`clearFocus()` during layout/draw/sync can dismiss the IME keyboard mid-typing",
                    )
                    .help("Keep focus on active IME targets during scroll/resize and only clear on explicit tap-outside")
                    .encode(),
                );
            }
            if trimmed.contains("FLAG_NOT_FOCUSABLE") || trimmed.contains("FLAG_ALT_FOCUSABLE_IM") {
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA009",
                        mod_path,
                        ln,
                        col,
                        "Window flag blocks IME soft-keyboard input (`FLAG_NOT_FOCUSABLE` / `FLAG_ALT_FOCUSABLE_IM`)",
                    )
                    .help("Avoid this flag on dialogs/popups hosting editable text inputs")
                    .encode(),
                );
            }
        }

        // KORA010: Unbalanced pushParent / beginMount without defer popParent / endMount.
        if let Some((open_fn, close_fn)) = if trimmed.contains(".pushParent(") {
            Some(("pushParent", "popParent"))
        } else if trimmed.contains(".beginMount(") {
            Some(("beginMount", "endMount"))
        } else {
            None
        } {
            let lookahead = &lines[(idx + 1).min(lines.len())..(idx + 10).min(lines.len())];
            let has_match = lookahead.iter().any(|l| {
                let t = strip_comment(l).trim();
                (t.contains("defer ") && t.contains(close_fn))
                    || (t.contains("finally:") || t.contains(close_fn))
            });
            if !has_match {
                let recv_end = trimmed.find(&format!(".{open_fn}(")).unwrap_or(0);
                let recv = trimmed[..recv_end].split_whitespace().last().unwrap_or("ctx");
                let fix_txt = format!("{}{}", " ".repeat(indent), format!("defer {recv}.{close_fn}()\n"));
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA010",
                        mod_path,
                        ln,
                        col,
                        format!("`{open_fn}(...)` without a matching `defer {recv}.{close_fn}()`"),
                    )
                    .help(format!("Add `defer {recv}.{close_fn}()` right after `{open_fn}` so early returns/errors never corrupt the parent stack"))
                    .fix(QuickFix::insert_at(
                        format!("Insert `defer {recv}.{close_fn}()`"),
                        ln + 1,
                        1,
                        fix_txt,
                    ))
                    .encode(),
                );
            }
        }

        // KORA011: Hardcoded ARGB hex color literals outside token files.
        if opts.strict_tokens && !in_tokens_pkg && !trimmed.starts_with("static const ") && !trimmed.starts_with("const ") {
            for (argb, raw_hex, offset) in extract_hex_colors(trimmed) {
                // Skip pure transparent/black/white alpha masks like 0x00000000 or 0xFFFFFFFF? Flag opaque non-white/black colors!
                if argb == 0x00000000 || argb == 0x00FFFFFF {
                    continue;
                }
                let (tok_name, tok_expr, _) = nearest_color_token(argb);
                let scol = col.saturating_add(offset as u64);
                let send = scol.saturating_add(raw_hex.len() as u64);
                diags.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA011",
                        mod_path,
                        ln,
                        scol,
                        format!("Hardcoded color literal '{raw_hex}' bypasses dynamic MD3e theming (nearest token: `{tok_name}`)"),
                    )
                    .end_col(send)
                    .help(format!("Use `ctx.{tok_expr}` or `Md3eStyle.ROLE_*` instead"))
                    .encode(),
                );
            }
        }

        // KORA012: Deprecated Android / Kora APIs (targetSdk 36).
        for (needle, msg, help) in [
            ("setStatusBarColor(", "`setStatusBarColor` is deprecated under edge-to-edge targetSdk 36", "Remove it and use `WindowInsetsController.setSystemBarsAppearance` + edge-to-edge insets"),
            ("setNavigationBarColor(", "`setNavigationBarColor` is deprecated under edge-to-edge targetSdk 36", "Remove it and let edge-to-edge system bar scrims apply automatically"),
            ("setStatusBarContrastEnforced(", "`setStatusBarContrastEnforced` is deprecated on Android 15+/targetSdk 36", "Remove it and draw translucent system-bar backgrounds manually"),
            ("setNavigationBarContrastEnforced(", "`setNavigationBarContrastEnforced` is deprecated on Android 15+/targetSdk 36", "Remove it and draw translucent system-bar backgrounds manually"),
            ("getDefaultDisplay(", "`WindowManager.getDefaultDisplay()` is deprecated since API 30", "Use `Activity.getDisplay()` or `WindowMetricsCalculator`"),
            ("setSystemUiVisibility(", "`View.setSystemUiVisibility()` is deprecated since API 30", "Use `WindowInsetsController` instead"),
        ] {
            if let Some(pos) = trimmed.find(needle) {
                let scol = col.saturating_add(pos as u64);
                diags.push(
                    DiagBuilder::new("warning", "KORA012", mod_path, ln, scol, msg)
                        .span_len(needle.len() - 1)
                        .help(help)
                        .encode(),
                );
            }
        }
    }
}

fn find_suspect_signal_set(trimmed: &str) -> Option<&str> {
    let pos = trimmed.find(".set(")?;
    let prefix = &trimmed[..pos];
    let recv = prefix
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()?;
    if recv.is_empty() {
        return None;
    }
    if NON_SIGNAL_SET_RECEIVERS.contains(&recv) {
        return None;
    }
    if recv.ends_with("Paint") || recv.ends_with("Rect") || recv.ends_with("Map") || recv.ends_with("List") {
        return None;
    }
    Some(recv)
}

fn is_non_signal_set_call(callee: &str) -> bool {
    if let Some((recv, _)) = callee.rsplit_once('.') {
        let leaf = recv.rsplit('.').next().unwrap_or(recv);
        if NON_SIGNAL_SET_RECEIVERS.contains(&leaf)
            || leaf.ends_with("Paint")
            || leaf.ends_with("Rect")
            || leaf.ends_with("Map")
        {
            return true;
        }
    }
    false
}

pub fn check_attrs_for_md2(mod_path: &str, attrs: &[Val], diags: &mut Vec<Vec<u8>>) {
    for attr in attrs {
        let line = attr.get_u64("line").unwrap_or(1);
        let col = attr.get_u64("col").unwrap_or(1);
        for item in attr.get_array("positional").unwrap_or(&[]) {
            if let Some(s) = attr_val_str(item) && is_md2_icon_ref(s) {
                diags.push(
                    DiagBuilder::new("warning", "KORA003", mod_path, line, col, format!("Deprecated MD2 icon reference '{s}' in attribute"))
                        .help("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`")
                        .encode(),
                );
            }
        }
        if let Some(Val::Map(named)) = attr.get("named") {
            for (_, v) in named {
                if let Some(s) = attr_val_str(v) && is_md2_icon_ref(s) {
                    diags.push(
                        DiagBuilder::new("warning", "KORA003", mod_path, line, col, format!("Deprecated MD2 icon reference '{s}' in attribute"))
                            .help("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`")
                            .encode(),
                    );
                }
            }
        }
    }
}

pub fn check_attrs_for_symbols(mod_path: &str, attrs: &[Val], diags: &mut Vec<Vec<u8>>) {
    for attr in attrs {
        let line = attr.get_u64("line").unwrap_or(1);
        let col = attr.get_u64("col").unwrap_or(1);
        for item in attr.get_array("positional").unwrap_or(&[]) {
            if let Some(s) = attr_val_str(item) && s.starts_with("Symbol.") && !is_known_symbol(s) {
                diags.push(
                    DiagBuilder::new("warning", "KORA003", mod_path, line, col, format!("Unknown Material Symbols Rounded constant '{s}'"))
                        .help("Verify the icon constant exists in `kora.gfx.Symbol`")
                        .encode(),
                );
            }
        }
        if let Some(Val::Map(named)) = attr.get("named") {
            for (k, v) in named {
                if let Some(s) = attr_val_str(v)
                    && ((k == "symbol" || k == "icon") || s.starts_with("Symbol."))
                    && !is_known_symbol(s)
                {
                    diags.push(
                        DiagBuilder::new("warning", "KORA003", mod_path, line, col, format!("Unknown Material Symbols Rounded constant '{s}'"))
                            .help("Verify the icon constant exists in `kora.gfx.Symbol`")
                            .encode(),
                    );
                }
            }
        }
    }
}

pub fn is_signal_mutation_call(callee: &str) -> bool {
    callee == "set"
        || callee == "toggle"
        || callee == "setValue"
        || callee.ends_with(".set")
        || callee.ends_with(".toggle")
        || callee.ends_with(".setValue")
}

pub fn is_frame_hot_hazard(callee: &str, has_log_import: bool) -> bool {
    matches!(
        callee,
        "sleep"
            | "Thread.sleep"
            | "File"
            | "java.io.File"
            | "HttpURLConnection"
            | "java.net.HttpURLConnection"
            | "OkHttpClient"
            | "JSONObject"
            | "SimpleDateFormat"
            | "BlurMaskFilter"
            | "saveLayer"
            | "Canvas.saveLayer"
            | "BitmapFactory.decodeFile"
            | "BitmapFactory.decodeStream"
            | "BitmapFactory.decodeResource"
            | "BitmapFactory.decodeByteArray"
            | "gc"
            | "System.gc"
            | "Log.d"
            | "Log.i"
            | "Log.w"
            | "Log.e"
            | "Thread.join"
            | "join"
    ) || callee.ends_with(".sleep")
        || callee.ends_with(".gc")
        || callee.ends_with(".saveLayer")
        || callee.ends_with(".decodeFile")
        || callee.ends_with(".decodeStream")
        || callee.ends_with(".decodeResource")
        || callee.ends_with(".decodeByteArray")
        || (has_log_import && matches!(callee, "Log.d" | "Log.i" | "Log.w" | "Log.e"))
}

pub fn is_render_alloc_hazard(callee: &str) -> bool {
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
            | "android.graphics.Paint"
            | "Path"
            | "android.graphics.Path"
            | "RectF"
            | "android.graphics.RectF"
            | "Matrix"
            | "android.graphics.Matrix"
            | "Shader"
            | "android.graphics.Shader"
            | "StringBuilder"
            | "java.lang.StringBuilder"
            | "DecimalFormat"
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

/// Tightened exemptions: avoid matching `onboarding()` or `createString()`!
pub fn is_kora_call_exempt(f: &Val, owner: Option<&str>) -> bool {
    let fname = f.get_str("name").unwrap_or("");
    if matches!(fname, "main" | "onCreate" | "init" | "setup" | "render" | "mount") {
        return true;
    }
    if fname.starts_with("__") {
        return true;
    }
    // Scoped CamelCase prefixes (`buildCard`, `renderRoot`, `showDialog`, `onClick`, `testFoo`).
    const CAMEL_PREFIXES: &[&str] = &[
        "build", "render", "mount", "create", "show", "preview", "on", "test", "main",
    ];
    for p in CAMEL_PREFIXES {
        if let Some(rest) = fname.strip_prefix(p)
            && (rest.is_empty()
                || rest.starts_with('_')
                || rest.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        {
            return true;
        }
    }
    if owner.is_some_and(|o| o.ends_with("Activity") || o.ends_with("Page") || o.starts_with("Preview_"))
        && f.get_array("params").unwrap_or(&[]).iter().any(|p| {
            let pt = p.get_str("type").unwrap_or("");
            pt == "KoraContext" || pt.ends_with(".KoraContext")
        })
    {
        return true;
    }
    f.get_array("params").unwrap_or(&[]).iter().any(|p| {
        let pname = p.get_str("name").unwrap_or("");
        let ptype = p.get_str("type").unwrap_or("");
        pname == "ctx" || pname == "context" || ptype == "KoraContext" || ptype.ends_with(".KoraContext")
    })
}

pub fn count_required_params(f: &Val) -> usize {
    f.get_array("params")
        .unwrap_or(&[])
        .iter()
        .filter(|p| !p.get_bool("has_default").unwrap_or(false))
        .count()
}

pub fn fn_line_col(f: &Val) -> (u64, u64) {
    if let Some(line) = f.get_u64("line") {
        return (line, f.get_u64("col").unwrap_or(1));
    }
    if let Some(first) = f.get_array("attrs").and_then(|a| a.first()) {
        return (
            first.get_u64("line").unwrap_or(1),
            first.get_u64("col").unwrap_or(1),
        );
    }
    (1, 1)
}

pub fn attr_val_str(v: &Val) -> Option<&str> {
    match v {
        Val::Text(s) => Some(s.as_str()),
        Val::Map(_) => v.get_str("ident"),
        _ => None,
    }
}

pub fn find_attr<'a>(decl: &'a Val, name: &str) -> Option<&'a Val> {
    decl.get_array("attrs")?
        .iter()
        .find(|a| a.get_str("name") == Some(name))
}

pub fn has_attr(decl: &Val, name: &str) -> bool {
    find_attr(decl, name).is_some()
}
