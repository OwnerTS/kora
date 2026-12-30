//! Phase 3 (`lower`): safe `@kora_error_boundary` disposal guards & optional metadata constants.
//!
//! Fixes the P0 primitive return-type bug (`bool -> false`, `f32 -> 0.0f`, `i64 -> 0`,
//! `f64 -> 0.0`, `i32 -> -1`, `void -> return`) instead of emitting invalid `return null`.

use crate::cbor::{Val, cbor_kv_str, cbor_kv_uint, cbor_map, cbor_str, empty_map, write_head};
use crate::checks::rules::has_attr;
use crate::options::PluginOptions;
use crate::phases::frontend::sanitize;

pub fn run_lower(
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
        if opts.error_boundaries && has_kora_ctx && has_attr(f, "kora_error_boundary")
            && let Some(p) = build_error_boundary_patch(f, None)
        {
            patches.push(p);
            lowered_count += 1;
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
                if opts.error_boundaries && has_kora_ctx && has_attr(m, "kora_error_boundary")
                    && let Some(p) = build_error_boundary_patch(m, Some(tname))
                {
                    patches.push(p);
                    lowered_count += 1;
                }
            }
        }
    }

    let safe_mod = sanitize(mod_name);
    if opts.should_emit_debug_meta()
        && (lowered_count > 0 || state_count > 0 || draw_count > 0 || measure_count > 0 || hot_count > 0)
    {
        let mut meta_src = String::new();
        if lowered_count > 0 {
            meta_src.push_str(&format!("const __kora_{safe_mod}_lowered: i32 = {lowered_count}\n"));
        }
        if state_count > 0 {
            meta_src.push_str(&format!("const __kora_{safe_mod}_states: i32 = {state_count}\n"));
        }
        if draw_count > 0 {
            meta_src.push_str(&format!("const __kora_{safe_mod}_draw: i32 = {draw_count}\n"));
        }
        if measure_count > 0 {
            meta_src.push_str(&format!("const __kora_{safe_mod}_measure: i32 = {measure_count}\n"));
        }
        if hot_count > 0 {
            meta_src.push_str(&format!("const __kora_{safe_mod}_hot: i32 = {hot_count}\n"));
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

pub fn default_return_for_type(ret_ty: &str) -> &'static str {
    match ret_ty.trim() {
        "void" | "_" | "" => "return",
        "bool" | "Bool" => "return false",
        "f32" | "Float" => "return 0.0f",
        "f64" | "Double" => "return 0.0",
        "i8" | "u8" | "i16" | "u16" | "i64" | "Long" => "return 0",
        "i32" | "Int" | "NodeId" => "return -1",
        _ => "return null",
    }
}

fn build_error_boundary_patch(f: &Val, owner: Option<&str>) -> Option<Vec<u8>> {
    let fname = f.get_str("name")?;
    if fname.is_empty() {
        return None;
    }
    let ret_ty = f.get_str("return_type").unwrap_or("void");
    let ret_stmt = default_return_for_type(ret_ty);
    let prefix = format!(
        "val __kora_eb_ctx = KoraContext.active()\nif __kora_eb_ctx != null && __kora_eb_ctx.isDisposed:\n    {ret_stmt}"
    );

    let mut p = Vec::new();
    cbor_map(&mut p, 4 + usize::from(owner.is_some()));
    cbor_kv_str(&mut p, "op", "wrap_fn_body");
    cbor_kv_str(&mut p, "fn_name", fname);
    if let Some(o) = owner {
        cbor_kv_str(&mut p, "owner_type", o);
    }
    cbor_kv_str(&mut p, "prefix", &prefix);
    cbor_kv_str(&mut p, "suffix", "");
    Some(p)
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
