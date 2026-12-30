//! Phase 1 (`frontend`): module metadata constants & rich launchable `@kora_preview` Activities.
//!
//! Supports:
//! `@kora_preview(name="...", dark=true, fontScale=1.3, seed=0xFF6750A4, widthDp=412, heightDp=915, device="phone"|"tablet"|"foldable", locale="ru")`
//! - No deprecated `setStatusBarColor` / `setNavigationBarColor` / `*ContrastEnforced` calls!
//! - Wraps preview invocation with `ErrorBoundary.runSafe` (when in scope) or `try/catch`.
//! - Supports both top-level functions and `object`/`class` static methods.

use crate::cbor::{Val, cbor_kv_str, cbor_map, empty_map};
use crate::checks::SdkCaps;
use crate::checks::rules::{count_required_params, find_attr, has_attr};
use crate::options::PluginOptions;

pub fn run_frontend(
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
    if opts.should_emit_debug_meta() && (comp_count > 0 || prev_count > 0) {
        code.push_str(&format!(
            "const __kora_{safe_mod}_components: i32 = {comp_count}\nconst __kora_{safe_mod}_previews: i32 = {prev_count}\n"
        ));
    }

    let has_activity = has_import(imports, "Activity");
    let has_kora_activity = has_import(imports, "KoraActivity");
    let sdk_allows_activity = sdk_caps.has_activity.unwrap_or(true);

    if opts.previews && sdk_allows_activity && (has_activity || has_kora_activity) {
        let base_cls = if has_activity { "Activity" } else { "KoraActivity" };

        for f in fns {
            emit_preview_activity(&mut code, f, None, base_cls, types, imports);
        }
        for td in types {
            let tname = td.get_str("name").unwrap_or("");
            if tname.is_empty() || tname.starts_with("Preview_") {
                continue;
            }
            for m in td.get_array("methods").unwrap_or(&[]) {
                if m.get_bool("is_static").unwrap_or(false) {
                    emit_preview_activity(&mut code, m, Some(tname), base_cls, types, imports);
                }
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

fn emit_preview_activity(
    code: &mut String,
    f: &Val,
    owner: Option<&str>,
    base_cls: &str,
    types: &[Val],
    imports: &[Val],
) {
    let Some(prev_attr) = find_attr(f, "kora_preview") else {
        return;
    };
    if !has_attr(f, "kora_component") || count_required_params(f) > 0 {
        return;
    }
    let fname = f.get_str("name").unwrap_or("Preview");
    let cls_name = match owner {
        Some(o) => format!("Preview_{}_{}", sanitize(o), sanitize(fname)),
        None => format!("Preview_{}", sanitize(fname)),
    };
    if types.iter().any(|t| t.get_str("name") == Some(cls_name.as_str())) {
        return;
    }

    let call_target = match owner {
        Some(o) => format!("{o}.{fname}()"),
        None => format!("{fname}()"),
    };
    let ret_ty = f.get_str("return_type").unwrap_or("void");
    let named = prev_attr.get("named");

    let dark_opt = named.and_then(|n| n.get_bool("dark"));
    let font_scale = named.and_then(|n| n.get_f64("fontScale"));
    let seed = named.and_then(|n| n.get("seed")).and_then(Val::as_i64);
    let device = named.and_then(|n| n.get_str("device"));
    let width_dp = named.and_then(|n| n.get_f64("widthDp")).or_else(|| match device {
        Some("phone") => Some(412.0),
        Some("tablet") => Some(1024.0),
        Some("foldable") => Some(673.0),
        _ => None,
    });
    let height_dp = named.and_then(|n| n.get_f64("heightDp")).or_else(|| match device {
        Some("phone") => Some(915.0),
        Some("tablet") => Some(768.0),
        Some("foldable") => Some(841.0),
        _ => None,
    });

    let has_node_pool = has_import(imports, "NodePool");
    let has_insets = has_import(imports, "KoraInsets");
    let has_layout = has_import(imports, "KoraLayout");
    let has_dynamic_color = has_import(imports, "DynamicColor");
    let has_error_boundary = has_import(imports, "ErrorBoundary");

    let box_kind = if has_node_pool { "NodePool.NK_BOX" } else { "0" };
    let mount_target = if has_layout && has_node_pool { "__pcenter" } else { "__pwrap" };

    let mut config_stmts = String::new();
    if let Some(d) = dark_opt {
        config_stmts.push_str(&format!("        __pctx.setDark({d})\n"));
    }
    if let Some(fs) = font_scale {
        config_stmts.push_str(&format!("        __pctx.fontScale = {fs:.2}f\n"));
    }
    if has_dynamic_color {
        if let Some(seed_val) = seed {
            let u = seed_val as u32;
            config_stmts.push_str(&format!(
                "        __pctx.setColors(DynamicColor.fromSeed(0x{u:08X} as i32, __pctx.dark))\n"
            ));
        } else {
            config_stmts.push_str(
                "        __pctx.setColors(DynamicColor.systemScheme(self, __pctx.dark))\n",
            );
        }
    }

    let (viewport_w, viewport_h) = match (width_dp, height_dp) {
        (Some(w), Some(h)) => (format!("__pctx.dp({w:.1}f)"), format!("__pctx.dp({h:.1}f)")),
        (Some(w), None) => (format!("__pctx.dp({w:.1}f)"), "-2.0f".to_string()),
        (None, Some(h)) => ("-2.0f".to_string(), format!("__pctx.dp({h:.1}f)")),
        (None, None) => ("-2.0f".to_string(), "-2.0f".to_string()),
    };

    let (wrap_open, wrap_close, insets_stmt) = if has_layout && has_node_pool {
        let ins = if has_insets {
            "        KoraInsets.applySystemInsets(__phost, __pctx, __pwrap)\n"
        } else {
            "        __pctx.pool.setPadding(__pwrap, 0.0f, __pctx.dp(48.0f), 0.0f, __pctx.dp(24.0f))\n"
        };
        (
            format!(
                "        val __pcenter = KoraLayout.column(__pctx, 0.0f, 16.0f, NodePool.AL_CENTER, null)\n        __pctx.pool.setSize(__pcenter, {viewport_w}, {viewport_h})\n        __pctx.pool.mainAlign[__pcenter] = NodePool.AL_CENTER\n        __pctx.pushParent(__pcenter)\n        defer __pctx.popParent()\n"
            ),
            String::new(),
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
            String::new(),
            ins.to_string(),
        )
    };

    let mount_inner = if ret_ty == "i32" || ret_ty == "NodeId" {
        if has_error_boundary {
            format!(
                "        val __prootBox = [i32; 1]\n        __prootBox[0] = -1\n        ErrorBoundary.runSafe(__pctx, \"preview_{fname}\", || => {{\n            __prootBox[0] = {call_target}\n        }})\n        val __proot = __prootBox[0]\n        if __proot >= 0 && __pctx.pool.parent[__proot] != {mount_target}:\n            __pctx.pool.appendChild({mount_target}, __proot)"
            )
        } else {
            format!(
                "        try:\n            val __proot = {call_target}\n            if __proot >= 0 && __pctx.pool.parent[__proot] != {mount_target}:\n                __pctx.pool.appendChild({mount_target}, __proot)\n        catch __pe:\n            pass"
            )
        }
    } else if has_error_boundary {
        format!(
            "        ErrorBoundary.runSafe(__pctx, \"preview_{fname}\", || => {{\n            {call_target}\n        }})\n        if __pctx.rootId >= 0 && __pctx.pool.parent[__pctx.rootId] != {mount_target}:\n            __pctx.pool.appendChild({mount_target}, __pctx.rootId)"
        )
    } else {
        format!(
            "        try:\n            {call_target}\n            if __pctx.rootId >= 0 && __pctx.pool.parent[__pctx.rootId] != {mount_target}:\n                __pctx.pool.appendChild({mount_target}, __pctx.rootId)\n        catch __pe:\n            pass"
        )
    };

    let bundle_ty = if has_import(imports, "Bundle") {
        "Bundle"
    } else {
        "android.os.Bundle"
    };

    let kora_ui_stub = if base_cls == "KoraActivity" {
        "\n    override fn onCreateUi(ctx: KoraContext) -> i32:\n        return -1\n"
    } else {
        ""
    };

    code.push_str(&format!(
        r#"class {cls_name} extends {base_cls}:
    var __kora_ctx: KoraContext = null
{kora_ui_stub}
    override fn onCreate(savedInstanceState: {bundle_ty}):
        super.onCreate(savedInstanceState)
        val __pwin = self.getWindow()
        if __pwin != null:
            __pwin.setDecorFitsSystemWindows(false)
        val __pctx = KoraContext(self)
        self.__kora_ctx = __pctx
{config_stmts}        KoraContext.setActive(__pctx)
        val __phost = KoraHostView(self)
        __phost.bindContext(__pctx)
        val __pwrap = __pctx.pool.alloc({box_kind})
        __pctx.pool.setSize(__pwrap, -2.0f, -2.0f)
        __pctx.pool.bgColor[__pwrap] = __pctx.colors.background
        __pctx.pushParent(__pwrap)
        defer __pctx.popParent()
{wrap_open}{mount_inner}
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

pub fn has_import(imports: &[Val], leaf: &str) -> bool {
    let suffix = format!(".{leaf}");
    imports
        .iter()
        .any(|im| matches!(im, Val::Text(s) if s == leaf || s.ends_with(&suffix)))
}

pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}
