//! Phase 4 (`pack`): release-safe preview manifest entries, gated reports, and build report asset.

use crate::cbor::{
    Val, cbor_bytes, cbor_kv_bool, cbor_kv_str, cbor_map, cbor_str, empty_map, write_head,
};
use crate::checks::rules::{find_attr, has_attr};
use crate::options::PluginOptions;
use crate::phases::frontend::sanitize;

pub fn run_pack(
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
    let mut preview_names: Vec<String> = Vec::new();

    if opts.previews {
        for f in fns {
            emit_preview_pack(f, None, mod_name, pkg, summary, types, opts.preview_exported, &mut preview_names, &mut patches);
        }
        for td in types {
            let tname = td.get_str("name").unwrap_or("");
            if tname.is_empty() || tname.starts_with("Preview_") {
                continue;
            }
            for m in td.get_array("methods").unwrap_or(&[]) {
                if m.get_bool("is_static").unwrap_or(false) {
                    emit_preview_pack(m, Some(tname), mod_name, pkg, summary, types, opts.preview_exported, &mut preview_names, &mut patches);
                }
            }
        }
    }

    if opts.should_emit_report() && stats.total() > 0 {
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
            "string \"kora_report_{safe_mod}\" \"{}\"\n",
            escape_kdl(&report_val)
        );
        let mut pr = Vec::new();
        cbor_map(&mut pr, 3);
        cbor_kv_str(&mut pr, "op", "emit_resource_kdl");
        cbor_kv_str(&mut pr, "path", &format!("values/kora_report_{safe_mod}.kdl"));
        cbor_kv_str(&mut pr, "content", &res_kdl);
        patches.push(pr);

        let mut pm = Vec::new();
        cbor_map(&mut pm, 5);
        cbor_kv_str(&mut pm, "op", "emit_manifest");
        cbor_kv_str(&mut pm, "kind", "meta-data");
        cbor_kv_str(&mut pm, "name", &format!("kora.module.{safe_mod}"));
        cbor_kv_str(&mut pm, "value", &report_val);
        cbor_kv_bool(&mut pm, "exported", false);
        patches.push(pm);
    }

    if opts.should_emit_report_asset() && stats.total() > 0 {
        let safe_mod = sanitize(&mod_name.to_ascii_lowercase());
        let mut kdl = String::new();
        kdl.push_str(&format!(
            "kora-report module=\"{}\" package=\"{}\" {{\n",
            escape_kdl(mod_name),
            escape_kdl(pkg)
        ));
        kdl.push_str(&format!("    components {}\n", stats.components));
        kdl.push_str(&format!("    previews {}\n", stats.previews));
        kdl.push_str(&format!("    error-boundaries {}\n", stats.boundaries));
        kdl.push_str(&format!("    states {}\n", stats.states));
        kdl.push_str(&format!("    draws {}\n", stats.draws));
        kdl.push_str(&format!("    measures {}\n", stats.measures));
        kdl.push_str(&format!("    frame-hot {}\n", stats.hots));
        kdl.push_str(&format!("    preview-exported #{}\n", opts.preview_exported));
        for pn in &preview_names {
            kdl.push_str(&format!("    preview \"{}\"\n", escape_kdl(pn)));
        }
        kdl.push_str("}\n");

        let mut pa = Vec::new();
        cbor_map(&mut pa, 3);
        cbor_kv_str(&mut pa, "op", "emit_asset");
        cbor_kv_str(&mut pa, "path", &format!("kora_build_report_{safe_mod}.kdl"));
        cbor_str(&mut pa, "bytes");
        cbor_bytes(&mut pa, kdl.as_bytes());
        patches.push(pa);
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

#[allow(clippy::too_many_arguments)]
fn emit_preview_pack(
    f: &Val,
    owner: Option<&str>,
    mod_name: &str,
    pkg: &str,
    summary: &Val,
    types: &[Val],
    preview_exported: bool,
    preview_names: &mut Vec<String>,
    patches: &mut Vec<Vec<u8>>,
) {
    let Some(prev) = find_attr(f, "kora_preview") else {
        return;
    };
    let fname = f.get_str("name").unwrap_or("Preview");
    let act_cls = match owner {
        Some(o) => format!("Preview_{}_{}", sanitize(o), sanitize(fname)),
        None => format!("Preview_{}", sanitize(fname)),
    };
    if !types.iter().any(|t| t.get_str("name") == Some(act_cls.as_str())) {
        return;
    }
    let label = prev
        .get("named")
        .and_then(|n| n.get_str("name"))
        .unwrap_or(fname);
    preview_names.push(label.to_string());
    let safe_lower = sanitize(&act_cls.trim_start_matches("Preview_").to_ascii_lowercase());

    let res_kdl = format!(
        "string \"kora_preview_{safe_lower}\" \"{}\"\n",
        escape_kdl(label)
    );
    let mut pr = Vec::new();
    cbor_map(&mut pr, 3);
    cbor_kv_str(&mut pr, "op", "emit_resource_kdl");
    cbor_kv_str(&mut pr, "path", &format!("values/kora_preview_{safe_lower}.kdl"));
    cbor_kv_str(&mut pr, "content", &res_kdl);
    patches.push(pr);

    let mut pm = Vec::new();
    cbor_map(&mut pm, 5);
    cbor_kv_str(&mut pm, "op", "emit_manifest");
    cbor_kv_str(&mut pm, "kind", "meta-data");
    cbor_kv_str(&mut pm, "name", &format!("kora.preview.{fname}"));
    cbor_kv_str(&mut pm, "value", &format!("{pkg}.{mod_name}::{label}"));
    cbor_kv_bool(&mut pm, "exported", false);
    patches.push(pm);

    let act_fqcn = if let Some(mc) = summary.get_str("module_class") {
        format!("{pkg}.{mc}${act_cls}")
    } else {
        format!("{pkg}.{act_cls}")
    };
    let mut pa = Vec::new();
    cbor_map(&mut pa, 6);
    cbor_kv_str(&mut pa, "op", "emit_manifest");
    cbor_kv_str(&mut pa, "kind", "activity");
    cbor_kv_str(&mut pa, "name", &act_fqcn);
    cbor_kv_bool(&mut pa, "exported", preview_exported);
    cbor_kv_bool(&mut pa, "launcher", false);
    cbor_kv_str(&mut pa, "label", &format!("Preview: {label}"));
    patches.push(pa);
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
