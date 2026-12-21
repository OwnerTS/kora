//! Phase 0 (`map-foreign`) Content Mapper for `.kora` declarative components.
//!
//! Translates indented `.kora` single-file component templates directly into pure
//! retained reactive GL-26 code targeting `kora.core` (`KoraContext`, `NodePool`,
//! `Signal*`, `NK_*`, `NF_*`, `DF_*`) with exact line/column source mappings.
//! No Compose `SlotTable`, `__composer`, or `__changed` artifacts are emitted.

use std::collections::BTreeSet;

use crate::cbor::{cbor_array, cbor_kv_str, cbor_kv_uint, cbor_map, cbor_str, encode_diag};

// Exact 212 Material Symbols Rounded constants generated in `src/gfx/symbol_ids.manda`.
pub const KNOWN_SYMBOLS: &[&str] = &[
    "HOME", "EXPLORE", "MENU", "MENU_OPEN", "MORE_VERT", "MORE_HORIZ",
    "APPS", "GRID_VIEW", "VIEW_LIST", "DASHBOARD", "SPACE_DASHBOARD",
    "WIDGETS", "LAYERS", "CATEGORY", "WAND_STARS", "ROCKET_LAUNCH",
    "EXTENSION", "WORKSPACES", "ARROW_BACK", "ARROW_FORWARD",
    "ARROW_UPWARD", "ARROW_DOWNWARD", "CHEVRON_LEFT", "CHEVRON_RIGHT",
    "KEYBOARD_ARROW_DOWN", "KEYBOARD_ARROW_UP", "UNFOLD_MORE", "UNFOLD_LESS",
    "SWAP_HORIZ", "SWAP_VERT", "OPEN_IN_NEW", "FULLSCREEN", "FULLSCREEN_EXIT",
    "SYNC_ALT", "ADD", "REMOVE", "CLOSE", "CHECK", "DONE_ALL", "SEARCH",
    "REFRESH", "SYNC", "EDIT", "DELETE", "SAVE", "SHARE", "DOWNLOAD",
    "UPLOAD", "CONTENT_COPY", "CONTENT_PASTE", "UNDO", "REDO", "SEND",
    "ARCHIVE", "PRINT", "QR_CODE", "LINK", "ATTACH_FILE", "FLAG", "LOGOUT",
    "FAVORITE", "STAR", "STARS", "BOOKMARK", "THUMB_UP", "THUMB_DOWN",
    "RADIO_BUTTON_CHECKED", "RADIO_BUTTON_UNCHECKED", "CHECK_BOX",
    "CHECK_BOX_OUTLINE_BLANK", "INDETERMINATE_CHECK_BOX", "TOGGLE_ON",
    "TOGGLE_OFF", "KEEP", "LABEL", "SELL", "VISIBILITY", "VISIBILITY_OFF",
    "LOCK", "LOCK_OPEN", "KEY", "SHIELD", "VERIFIED", "VERIFIED_USER",
    "SETTINGS", "TUNE", "SLIDERS", "FILTER_LIST", "FILTER_ALT", "SORT",
    "PALETTE", "FORMAT_PAINT", "BRUSH", "COLORIZE", "CONTRAST",
    "LIGHT_MODE", "DARK_MODE", "GRADIENT", "BLUR_ON", "ANIMATION",
    "MOTION_PHOTOS_ON", "SPEED", "BOLT", "TIMER", "MEMORY", "CODE",
    "TERMINAL", "BUG_REPORT", "BUILD", "SCIENCE", "ANALYTICS",
    "FORMAT_BOLD", "FORMAT_ITALIC", "FORMAT_UNDERLINED",
    "FORMAT_STRIKETHROUGH", "FORMAT_ALIGN_LEFT", "FORMAT_ALIGN_CENTER",
    "FORMAT_ALIGN_RIGHT", "FORMAT_LIST_BULLETED", "FORMAT_LIST_NUMBERED",
    "CHECKLIST", "TITLE", "TEXT_FIELDS", "DESCRIPTION", "KEYBOARD",
    "PERSON", "PERSON_ADD", "GROUP", "ACCOUNT_CIRCLE", "FACE", "MAIL",
    "INBOX", "DRAFTS", "CHAT", "CHAT_BUBBLE", "FORUM", "CALL", "VIDEOCAM",
    "MIC", "MIC_OFF", "NOTIFICATIONS", "NOTIFICATIONS_ACTIVE",
    "NOTIFICATIONS_OFF", "CAMPAIGN", "INFO", "HELP", "WARNING", "ERROR",
    "CHECK_CIRCLE", "CANCEL", "ADD_CIRCLE", "DO_NOT_DISTURB_ON",
    "SCHEDULE", "ALARM", "CALENDAR_TODAY", "CALENDAR_MONTH", "EVENT",
    "DATE_RANGE", "HISTORY", "UPDATE", "PLAY_ARROW", "PAUSE", "STOP",
    "SKIP_NEXT", "SKIP_PREVIOUS", "REPLAY", "VOLUME_UP", "VOLUME_OFF",
    "MUSIC_NOTE", "HEADPHONES", "IMAGE", "PHOTO_CAMERA", "MOVIE", "FOLDER",
    "FOLDER_OPEN", "CLOUD", "CLOUD_UPLOAD", "CLOUD_DOWNLOAD", "STACKS",
    "DEPLOYED_CODE", "WIFI", "WIFI_OFF", "BLUETOOTH", "SIGNAL_CELLULAR_ALT",
    "BATTERY_FULL", "LOCATION_ON", "MAP", "SHOPPING_CART", "CREDIT_CARD",
    "PAYMENTS", "WALLET", "STORE", "ECO", "WB_SUNNY", "BEDTIME",
    "WATER_DROP", "LOCAL_FIRE_DEPARTMENT", "DIAMOND", "CIRCLE", "SQUARE",
    "DRAG_INDICATOR", "DRAG_HANDLE", "SWIPE", "TOUCH_APP", "ZOOM_IN",
    "ZOOM_OUT", "TABLET", "LAPTOP_MAC", "DATABASE", "SECURITY",
    "FINGERPRINT", "POWER_SETTINGS_NEW",
];

pub fn is_known_symbol(name: &str) -> bool {
    let norm = name.trim().strip_prefix("Symbol.").unwrap_or(name.trim());
    KNOWN_SYMBOLS.iter().any(|s| *s == norm)
}

#[derive(Clone, Debug)]
struct LineMap {
    gen_line: u64,
    src_line: u64,
    src_col: u64,
}

#[derive(Clone, Debug)]
struct StateDecl {
    name: String,
    signal_ctor: &'static str,
    init_expr: String,
    src_line: u64,
    src_col: u64,
}

#[derive(Clone, Debug)]
struct Prop {
    key: String,
    val: String,
}

#[derive(Clone, Debug)]
struct WidgetNode {
    kind: String,
    props: Vec<Prop>,
    children: Vec<WidgetNode>,
    src_line: u64,
    src_col: u64,
}

#[derive(Clone, Debug)]
struct ComponentDecl {
    name: String,
    params: String,
    attrs: Vec<(String, u64)>,
    states: Vec<StateDecl>,
    roots: Vec<WidgetNode>,
    src_line: u64,
    src_col: u64,
}

#[derive(Clone, Debug)]
pub struct MapResult {
    pub code: String,
    pub mappings: Vec<(u64, u64, u64)>,
    pub diagnostics: Vec<Vec<u8>>,
}

impl MapResult {
    pub fn to_cbor(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let field_count = 2 + usize::from(!self.diagnostics.is_empty());
        cbor_map(&mut out, field_count);
        cbor_kv_str(&mut out, "code", &self.code);
        cbor_str(&mut out, "mappings");
        cbor_array(&mut out, self.mappings.len());
        for (gl, sl, sc) in &self.mappings {
            cbor_map(&mut out, 3);
            cbor_kv_uint(&mut out, "gen_line", *gl);
            cbor_kv_uint(&mut out, "src_line", *sl);
            cbor_kv_uint(&mut out, "src_col", *sc);
        }
        if !self.diagnostics.is_empty() {
            cbor_str(&mut out, "diagnostics");
            cbor_array(&mut out, self.diagnostics.len());
            for d in &self.diagnostics {
                out.extend_from_slice(d);
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
struct WidgetSpec {
    node_kind: &'static str,
    is_container: bool,
    positional_prop: Option<&'static str>,
}

fn widget_spec(name: &str) -> Option<WidgetSpec> {
    match name {
        "Column" => Some(WidgetSpec { node_kind: "NodePool.NK_COLUMN", is_container: true, positional_prop: None }),
        "Row" => Some(WidgetSpec { node_kind: "NodePool.NK_ROW", is_container: true, positional_prop: None }),
        "Box" => Some(WidgetSpec { node_kind: "NodePool.NK_BOX", is_container: true, positional_prop: None }),
        "Surface" => Some(WidgetSpec { node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: None }),
        "Card" => Some(WidgetSpec { node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: None }),
        "Text" => Some(WidgetSpec { node_kind: "NodePool.NK_TEXT", is_container: false, positional_prop: Some("text") }),
        "Icon" => Some(WidgetSpec { node_kind: "NodePool.NK_ICON", is_container: false, positional_prop: Some("symbol") }),
        "Button" => Some(WidgetSpec { node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: Some("label") }),
        "Chip" => Some(WidgetSpec { node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: Some("label") }),
        "Switch" => Some(WidgetSpec { node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("checked") }),
        "Divider" => Some(WidgetSpec { node_kind: "NodePool.NK_DIVIDER", is_container: false, positional_prop: None }),
        "Badge" => Some(WidgetSpec { node_kind: "NodePool.NK_SURFACE", is_container: false, positional_prop: Some("label") }),
        "Spacer" => Some(WidgetSpec { node_kind: "NodePool.NK_SPACER", is_container: false, positional_prop: Some("height") }),
        "LinearWavyProgress" => Some(WidgetSpec { node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress") }),
        "LoadingIndicator" => Some(WidgetSpec { node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None }),
        _ => None,
    }
}

fn is_allowed_prop(key: &str) -> bool {
    matches!(
        key,
        "spacing" | "gap" | "padding" | "width" | "height" | "size" | "weight"
            | "align" | "maxLines" | "color" | "bg" | "fg" | "textColor"
            | "role" | "bgRole" | "shape" | "corner" | "radius" | "elevation"
            | "elevated" | "style" | "variant" | "symbol" | "trailingSymbol"
            | "filled" | "label" | "text" | "tonal" | "checked" | "enabled"
            | "progress" | "onClick"
    )
}

fn signal_ctor_for_type(ty: &str) -> Option<&'static str> {
    match ty.trim() {
        "i32" | "Int" => Some("SignalI32"),
        "f32" | "Float" => Some("SignalF32"),
        "bool" | "Bool" => Some("SignalBool"),
        "String" | "str" => Some("SignalStr"),
        "Object" => Some("SignalObj"),
        _ => None,
    }
}

pub fn map_kora_file(path: &str, text: &str, strict_tokens: bool) -> Result<MapResult, String> {
    let mut package_line: Option<String> = None;
    let mut user_imports: Vec<(String, u64)> = Vec::new();
    let mut pending_attrs: Vec<(String, u64)> = Vec::new();
    let mut components: Vec<ComponentDecl> = Vec::new();
    let mut diagnostics: Vec<Vec<u8>> = Vec::new();

    // Collect non-empty, non-comment logical lines with indent level.
    let mut lines: Vec<(usize, u64, u64, &str)> = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = (idx + 1) as u64;
        if raw.contains('\t') {
            return Err(format!("Tabs are not allowed in .kora files (line {}); use spaces", line_no));
        }
        let stripped = strip_comment(raw);
        let trimmed = stripped.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = raw.bytes().take_while(|b| *b == b' ').count();
        lines.push((indent, line_no, (indent + 1) as u64, trimmed));
    }

    let mut pos = 0usize;
    while pos < lines.len() {
        let (indent, line_no, col, text_line) = lines[pos];
        if indent != 0 {
            return Err(format!("Unexpected indentation at line {}: '{}'", line_no, text_line));
        }
        if let Some(pkg) = text_line.strip_prefix("package ") {
            package_line = Some(pkg.trim().to_string());
            pos += 1;
        } else if text_line.starts_with("import ") {
            user_imports.push((text_line.to_string(), line_no));
            pos += 1;
        } else if text_line.starts_with('@') {
            let attr_name = text_line
                .trim_start_matches('@')
                .split('(')
                .next()
                .unwrap_or("")
                .trim();
            if attr_name.is_empty() {
                return Err(format!("Invalid attribute syntax at line {}: '{}'", line_no, text_line));
            }
            pending_attrs.push((text_line.to_string(), line_no));
            pos += 1;
        } else if let Some(rest) = text_line.strip_prefix("component ") {
            let (name, params) = parse_component_header(rest, line_no)?;
            let attrs = std::mem::take(&mut pending_attrs);
            pos += 1;

            let mut states = Vec::new();
            let mut roots = Vec::new();

            if pos < lines.len() && lines[pos].0 > 0 {
                let body_indent = lines[pos].0;
                while pos < lines.len() && lines[pos].0 >= body_indent {
                    let (cur_indent, cur_line, cur_col, cur_text) = lines[pos];
                    if cur_indent != body_indent {
                        return Err(format!(
                            "Unexpected indentation at line {} (expected {} spaces, got {})",
                            cur_line, body_indent, cur_indent
                        ));
                    }
                    if let Some(srest) = cur_text.strip_prefix("state ") {
                        states.push(parse_state_decl(srest, cur_line, cur_col)?);
                        pos += 1;
                    } else {
                        let node = parse_widget_block(&lines, &mut pos, body_indent, path, strict_tokens, &mut diagnostics)?;
                        roots.push(node);
                    }
                }
            }

            components.push(ComponentDecl {
                name,
                params,
                attrs,
                states,
                roots,
                src_line: line_no,
                src_col: col,
            });
        } else {
            return Err(format!("Unsupported top-level .kora directive at line {}: '{}'", line_no, text_line));
        }
    }

    if !pending_attrs.is_empty() {
        let (attr, ln) = &pending_attrs[0];
        return Err(format!("Dangling attribute '{}' at line {} with no following component", attr, ln));
    }

    if components.is_empty() {
        return Err("Empty .kora file: expected at least one `component` declaration".to_string());
    }

    // Track exact symbol imports used so emitted GL-26 obeys the zero-unused-import rule.
    let mut used_core: BTreeSet<&'static str> = BTreeSet::new();
    used_core.insert("KoraContext");
    used_core.insert("NodePool");
    let mut used_md3e: BTreeSet<&'static str> = BTreeSet::new();
    let mut used_layout = false;
    let mut uses_symbol_obj = false;
    let mut uses_shape_consts: BTreeSet<String> = BTreeSet::new();

    // First pass: scan required imports across all components.
    for comp in &components {
        for st in &comp.states {
            used_core.insert(st.signal_ctor);
        }
        for r in &comp.roots {
            scan_imports_for_node(r, &mut uses_symbol_obj, &mut uses_shape_consts);
            scan_md3e_imports(r, &mut used_md3e, &mut used_layout);
        }
    }

    let mut code = String::new();
    let mut mappings: Vec<LineMap> = Vec::new();
    let mut gen_line: u64 = 1;

    let push_line = |code: &mut String, gl: &mut u64, line: &str| {
        code.push_str(line);
        code.push('\n');
        *gl += 1;
    };

    if let Some(pkg) = package_line {
        push_line(&mut code, &mut gen_line, &pkg_header(&pkg));
        push_line(&mut code, &mut gen_line, "");
    }

    // Emit user imports verbatim, avoiding duplicates for `Symbol`.
    let mut has_user_symbol_import = false;
    let mut existing_gfx_imports: BTreeSet<String> = BTreeSet::new();
    for (imp, ln) in &user_imports {
        if imp.contains("Symbol") {
            has_user_symbol_import = true;
        }
        if imp.starts_with("import kora.gfx:") {
            if let Some(rhs) = imp.split(':').nth(1) {
                for item in rhs.split(',') {
                    existing_gfx_imports.insert(item.trim().to_string());
                }
            }
        }
        mappings.push(LineMap { gen_line, src_line: *ln, src_col: 1 });
        push_line(&mut code, &mut gen_line, imp);
    }

    let core_list: Vec<&str> = used_core.into_iter().collect();
    let mut auto_gfx: Vec<String> = Vec::new();
    if uses_symbol_obj && !has_user_symbol_import {
        auto_gfx.push("Symbol".to_string());
    }
    for sh in uses_shape_consts {
        if !existing_gfx_imports.contains(&sh) {
            auto_gfx.push(sh);
        }
    }
    let md3e_list: Vec<&str> = used_md3e.into_iter().collect();

    // Emit canonical GL-26 nested structural `import:` block.
    push_line(&mut code, &mut gen_line, "import:");
    push_line(&mut code, &mut gen_line, "    kora:");
    push_line(&mut code, &mut gen_line, &format!("        core: {}", core_list.join(", ")));
    if !auto_gfx.is_empty() {
        push_line(&mut code, &mut gen_line, &format!("        gfx: {}", auto_gfx.join(", ")));
    }
    if used_layout {
        push_line(&mut code, &mut gen_line, "        layout.KoraLayout");
    }
    if !md3e_list.is_empty() {
        push_line(&mut code, &mut gen_line, &format!("        md3e: {}", md3e_list.join(", ")));
    }

    // Check for deprecated MD2 icon imports in user imports.
    for (imp, ln) in &user_imports {
        if is_md2_icon_ref(imp) {
            diagnostics.push(encode_diag(
                "warning",
                "KORA003",
                path,
                *ln,
                1,
                &format!("Deprecated MD2 icon import '{}' in .kora file", imp),
                Some("Use `import kora.gfx: Symbol` (Material Symbols Rounded) instead"),
            ));
        }
    }

    push_line(&mut code, &mut gen_line, "");

    for (ci, comp) in components.iter().enumerate() {
        if ci > 0 {
            push_line(&mut code, &mut gen_line, "");
        }
        let mut has_comp_attr = false;
        for (attr, ln) in &comp.attrs {
            if attr.starts_with("@kora_component") {
                has_comp_attr = true;
            }
            mappings.push(LineMap { gen_line, src_line: *ln, src_col: 1 });
            push_line(&mut code, &mut gen_line, attr);
        }
        if !has_comp_attr {
            mappings.push(LineMap { gen_line, src_line: comp.src_line, src_col: comp.src_col });
            push_line(&mut code, &mut gen_line, "@kora_component");
        }
        mappings.push(LineMap { gen_line, src_line: comp.src_line, src_col: comp.src_col });
        let sig = if comp.params.is_empty() {
            format!("fn {}() -> i32:", comp.name)
        } else {
            format!("fn {}({}) -> i32:", comp.name, comp.params)
        };
        push_line(&mut code, &mut gen_line, &sig);
        push_line(&mut code, &mut gen_line, "    val __kora_ctx = KoraContext.active()");
        push_line(&mut code, &mut gen_line, "    if __kora_ctx == null:");
        push_line(&mut code, &mut gen_line, "        return -1");
        push_line(&mut code, &mut gen_line, "    val __pool = __kora_ctx.pool");

        let mut state_names: Vec<String> = Vec::with_capacity(comp.states.len());
        for st in &comp.states {
            mappings.push(LineMap { gen_line, src_line: st.src_line, src_col: st.src_col });
            push_line(&mut code, &mut gen_line, &format!("    val {} = {}({})", st.name, st.signal_ctor, st.init_expr));
            push_line(&mut code, &mut gen_line, &format!("    {}.bindContext(__kora_ctx)", st.name));
            state_names.push(st.name.clone());
        }

        let mut next_id: usize = 0;
        let root_var = if comp.roots.len() == 1 {
            emit_node(
                &comp.roots[0],
                None,
                &state_names,
                &mut next_id,
                &mut code,
                &mut mappings,
                &mut gen_line,
            )
        } else {
            let rv = format!("__n{}", next_id);
            next_id += 1;
            mappings.push(LineMap { gen_line, src_line: comp.src_line, src_col: comp.src_col });
            push_line(&mut code, &mut gen_line, &format!("    val {} = __pool.alloc(NodePool.NK_COLUMN)", rv));
            for r in &comp.roots {
                let cv = emit_node(
                    r,
                    Some(&rv),
                    &state_names,
                    &mut next_id,
                    &mut code,
                    &mut mappings,
                    &mut gen_line,
                );
                let _ = cv;
            }
            rv
        };

        push_line(&mut code, &mut gen_line, &format!("    return {}", root_var));
    }

    Ok(MapResult {
        code,
        mappings: mappings
            .into_iter()
            .map(|m| (m.gen_line, m.src_line, m.src_col))
            .collect(),
        diagnostics,
    })
}

fn pkg_header(pkg: &str) -> String {
    format!("package {}", pkg.trim())
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escape = false;
    for (i, ch) in line.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_str {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if ch == '#' && !in_str {
            return &line[..i];
        }
    }
    line
}

fn parse_component_header(rest: &str, line_no: u64) -> Result<(String, String), String> {
    let trimmed = rest.trim();
    let Some(no_colon) = trimmed.strip_suffix(':') else {
        return Err(format!("Component declaration at line {} must end with ':'", line_no));
    };
    let head = no_colon.trim();
    if let Some(open) = head.find('(') {
        if !head.ends_with(')') {
            return Err(format!("Unclosed parameter list in component declaration at line {}", line_no));
        }
        let name = head[..open].trim();
        let params = head[open + 1..head.len() - 1].trim();
        validate_ident(name, "component name", line_no)?;
        Ok((name.to_string(), params.to_string()))
    } else {
        validate_ident(head, "component name", line_no)?;
        Ok((head.to_string(), String::new()))
    }
}

fn parse_state_decl(rest: &str, line_no: u64, col: u64) -> Result<StateDecl, String> {
    let Some((lhs, init_expr)) = rest.split_once('=') else {
        return Err(format!("State declaration at line {} must use `state name: Type = expr`", line_no));
    };
    let Some((name_raw, ty_raw)) = lhs.split_once(':') else {
        return Err(format!("State declaration at line {} is missing `: Type`", line_no));
    };
    let name = name_raw.trim();
    let ty = ty_raw.trim();
    let init = init_expr.trim();
    validate_ident(name, "state name", line_no)?;
    if init.is_empty() {
        return Err(format!("State '{}' at line {} is missing initializer expression", name, line_no));
    }
    let Some(signal_ctor) = signal_ctor_for_type(ty) else {
        return Err(format!(
            "Unsupported state type '{}' for '{}' at line {} (expected i32, f32, bool, String, or Object)",
            ty, name, line_no
        ));
    };
    Ok(StateDecl {
        name: name.to_string(),
        signal_ctor,
        init_expr: init.to_string(),
        src_line: line_no,
        src_col: col,
    })
}

fn parse_widget_block(
    lines: &[(usize, u64, u64, &str)],
    pos: &mut usize,
    expected_indent: usize,
    path: &str,
    strict_tokens: bool,
    diagnostics: &mut Vec<Vec<u8>>,
) -> Result<WidgetNode, String> {
    let (_, line_no, col, text_line) = lines[*pos];
    let has_colon = text_line.ends_with(':');
    let head = if has_colon {
        text_line[..text_line.len() - 1].trim()
    } else {
        text_line.trim()
    };

    let (kind, raw_args) = if let Some(open) = head.find('(') {
        if !head.ends_with(')') {
            return Err(format!("Unclosed '(' on widget at line {}: '{}'", line_no, text_line));
        }
        (head[..open].trim(), Some(&head[open + 1..head.len() - 1]))
    } else {
        (head, None)
    };

    let Some(spec) = widget_spec(kind) else {
        return Err(format!("Unsupported .kora widget '{}' at line {}", kind, line_no));
    };

    let mut props = Vec::new();
    if let Some(args_str) = raw_args {
        let items = split_top_level_commas(args_str, line_no)?;
        for (idx, item) in items.into_iter().enumerate() {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((k, v)) = split_top_level_eq(trimmed) {
                let key = k.trim();
                let val = v.trim();
                if !is_allowed_prop(key) {
                    return Err(format!("Unknown property '{}' on widget '{}' at line {}", key, kind, line_no));
                }
                if val.is_empty() {
                    return Err(format!("Empty value for property '{}' on '{}' at line {}", key, kind, line_no));
                }
                check_prop_diagnostics(path, line_no, col, key, val, strict_tokens, diagnostics);
                props.push(Prop { key: key.to_string(), val: val.to_string() });
            } else if idx == 0 {
                if let Some(pos_key) = spec.positional_prop {
                    check_prop_diagnostics(path, line_no, col, pos_key, trimmed, strict_tokens, diagnostics);
                    props.push(Prop { key: pos_key.to_string(), val: trimmed.to_string() });
                } else {
                    return Err(format!("Widget '{}' does not accept a positional argument at line {}", kind, line_no));
                }
            } else {
                return Err(format!("Expected `key=value` argument on '{}' at line {}: '{}'", kind, line_no, trimmed));
            }
        }
    }

    *pos += 1;
    let mut children = Vec::new();
    if has_colon {
        if *pos < lines.len() && lines[*pos].0 > expected_indent {
            let child_indent = lines[*pos].0;
            while *pos < lines.len() && lines[*pos].0 >= child_indent {
                let (ci, cl, _, ct) = lines[*pos];
                if ci != child_indent {
                    return Err(format!(
                        "Inconsistent child indentation at line {} (expected {} spaces, got {}): '{}'",
                        cl, child_indent, ci, ct
                    ));
                }
                if !spec.is_container {
                    return Err(format!("Leaf widget '{}' cannot have child nodes (line {})", kind, cl));
                }
                children.push(parse_widget_block(lines, pos, child_indent, path, strict_tokens, diagnostics)?);
            }
        }
    } else if *pos < lines.len() && lines[*pos].0 > expected_indent {
        return Err(format!("Missing ':' after '{}' before nested children at line {}", kind, line_no));
    }

    Ok(WidgetNode {
        kind: kind.to_string(),
        props,
        children,
        src_line: line_no,
        src_col: col,
    })
}

fn check_prop_diagnostics(
    path: &str,
    line_no: u64,
    col: u64,
    key: &str,
    val: &str,
    strict_tokens: bool,
    diagnostics: &mut Vec<Vec<u8>>,
) {
    if is_md2_icon_ref(val) {
        diagnostics.push(encode_diag(
            "warning",
            "KORA003",
            path,
            line_no,
            col,
            &format!("Deprecated MD2 icon reference '{}' in .kora template", val),
            Some("Use `Symbol.*` (Material Symbols Rounded) from `kora.gfx`"),
        ));
    } else if strict_tokens && (key == "symbol" || val.starts_with("Symbol.")) {
        if let Some(sym) = val.strip_prefix("Symbol.") {
            let sym_name = sym.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or(sym);
            if !is_known_symbol(sym_name) {
                diagnostics.push(encode_diag(
                    "warning",
                    "KORA003",
                    path,
                    line_no,
                    col,
                    &format!("Unknown Material Symbols Rounded constant 'Symbol.{}'", sym_name),
                    Some("Verify the symbol name against `kora.gfx.Symbol`"),
                ));
            }
        }
    }
}

pub fn is_md2_icon_ref(s: &str) -> bool {
    s.contains("Icons.Default")
        || s.contains("Icons.Filled")
        || s.contains("Icons.Rounded")
        || s.contains("Icons.Outlined")
        || s.contains("material-icons")
        || s.contains("material.icons")
        || s.contains("androidx.compose.material.icons")
}

fn scan_imports_for_node(
    node: &WidgetNode,
    uses_symbol_obj: &mut bool,
    uses_shape_consts: &mut BTreeSet<String>,
) {
    for p in &node.props {
        if p.val.contains("Symbol.") {
            *uses_symbol_obj = true;
        }
        if let Some(sh) = extract_shape_const(&p.val) {
            uses_shape_consts.insert(sh.to_string());
        }
    }

    for c in &node.children {
        scan_imports_for_node(c, uses_symbol_obj, uses_shape_consts);
    }
}

fn emit_node(
    node: &WidgetNode,
    parent_var: Option<&str>,
    state_names: &[String],
    next_id: &mut usize,
    code: &mut String,
    mappings: &mut Vec<LineMap>,
    gen_line: &mut u64,
) -> String {
    let push = |code: &mut String, gl: &mut u64, line: &str| {
        code.push_str(line);
        code.push('\n');
        *gl += 1;
    };

    let spec = widget_spec(&node.kind).unwrap();
    let var = format!("__n{}", *next_id);
    *next_id += 1;

    let get = |k: &str| node.props.iter().find(|p| p.key == k).map(|p| p.val.as_str());
    let tonal = get("tonal").is_some_and(|v| v == "true");
    let elevated = get("elevated").is_some_and(|v| v == "true");
    let filled = get("filled").is_some_and(|v| v == "true");
    let enabled_expr = get("enabled").unwrap_or("true");
    let corner_expr = get("corner")
        .or_else(|| get("radius"))
        .map(ensure_f32_literal);
    let elev_expr = get("elevation").map(ensure_f32_literal);
    let pad_expr = get("padding").map(ensure_f32_literal);
    let spacing_expr = get("spacing").or_else(|| get("gap")).map(ensure_f32_literal);
    let align_const = get("align").map(map_align);

    mappings.push(LineMap { gen_line: *gen_line, src_line: node.src_line, src_col: node.src_col });

    // Emit genuine retained MD3e widgets & layout containers (zero placeholder NK_CUSTOM nodes!).
    let mut handled_padding = false;
    let mut handled_spacing = false;
    let mut handled_corner = false;
    let mut handled_elev = false;
    let mut handled_click = false;
    let mut handled_size = false;
    let mut pushed_parent = false;

    match node.kind.as_str() {
        "Surface" => {
            let role = if let Some(r) = get("bgRole").or_else(|| get("role")) {
                map_color_role(r)
            } else if tonal {
                "Md3eStyle.ROLE_SURFACE_CONTAINER"
            } else {
                "Md3eStyle.ROLE_SURFACE"
            };
            let cr = corner_expr.clone().unwrap_or_else(|| "22.0f".to_string());
            let el = elev_expr.clone().unwrap_or_else(|| if elevated { "2.0f".to_string() } else { "0.0f".to_string() });
            let pd = pad_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let ov = get("bg").or_else(|| get("color")).unwrap_or("0");
            let clk = get("onClick").unwrap_or("null");
            push(
                code,
                gen_line,
                &format!(
                    "    val {} = Surface.create(__kora_ctx, {}, {}, {}, 0.0f, Md3eStyle.ROLE_OUTLINE_VARIANT, {}, {}, {}, null)",
                    var, role, cr, el, pd, ov, clk
                ),
            );
            handled_corner = true;
            handled_elev = true;
            handled_padding = true;
            handled_click = true;
            if !node.children.is_empty() {
                push(code, gen_line, &format!("    __kora_ctx.pushParent({})", var));
                pushed_parent = true;
            }
        }
        "Card" => {
            let variant = match get("variant") {
                Some("elevated") => "Card.VARIANT_ELEVATED",
                Some("outlined") => "Card.VARIANT_OUTLINED",
                Some("filled") => "Card.VARIANT_FILLED",
                _ => {
                    if elevated {
                        "Card.VARIANT_ELEVATED"
                    } else {
                        "Card.VARIANT_FILLED"
                    }
                }
            };
            let pd = pad_expr.clone().unwrap_or_else(|| "16.0f".to_string());
            let cr = corner_expr.clone().unwrap_or_else(|| "24.0f".to_string());
            let clk = get("onClick").unwrap_or("null");
            let w_raw = get("width").map(format_card_dim).unwrap_or_else(|| "-2.0f".to_string());
            let h_raw = get("height").map(format_card_dim).unwrap_or_else(|| "-1.0f".to_string());
            push(
                code,
                gen_line,
                &format!("    val {} = Card.create(__kora_ctx, {}, {}, {}, {}, false, {}, {}, null)", var, variant, pd, cr, clk, w_raw, h_raw),
            );
            handled_corner = true;
            handled_padding = true;
            handled_click = true;
            handled_size = true;
            if !node.children.is_empty() {
                push(code, gen_line, &format!("    __kora_ctx.pushParent({})", var));
                pushed_parent = true;
            }
        }
        "Column" => {
            let sp = spacing_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let pd = pad_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let al = align_const.unwrap_or("NodePool.AL_START");
            push(code, gen_line, &format!("    val {} = KoraLayout.column(__kora_ctx, {}, {}, {}, null)", var, sp, pd, al));
            handled_spacing = true;
            handled_padding = true;
            if !node.children.is_empty() {
                push(code, gen_line, &format!("    __kora_ctx.pushParent({})", var));
                pushed_parent = true;
            }
        }
        "Row" => {
            let sp = spacing_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let pd = pad_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let main_al = align_const.unwrap_or("NodePool.AL_START");
            push(code, gen_line, &format!("    val {} = KoraLayout.row(__kora_ctx, {}, {}, {}, NodePool.AL_CENTER, null)", var, sp, pd, main_al));
            handled_spacing = true;
            handled_padding = true;
            if !node.children.is_empty() {
                push(code, gen_line, &format!("    __kora_ctx.pushParent({})", var));
                pushed_parent = true;
            }
        }
        "Box" => {
            let pd = pad_expr.clone().unwrap_or_else(|| "0.0f".to_string());
            let w = format_dim(get("width").unwrap_or("-1.0f"));
            let h = format_dim(get("height").unwrap_or("-1.0f"));
            push(code, gen_line, &format!("    val {} = KoraLayout.box(__kora_ctx, {}, {}, {}, null)", var, pd, w, h));
            handled_padding = true;
            handled_size = true;
            if !node.children.is_empty() {
                push(code, gen_line, &format!("    __kora_ctx.pushParent({})", var));
                pushed_parent = true;
            }
        }
        "Text" => {
            let text_expr = get("text").or_else(|| get("label")).unwrap_or("\"\"");
            let type_role = map_type_role(get("style").unwrap_or("bodyMedium"));
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE");
            let max_lines = get("maxLines").unwrap_or("0");
            let al = align_const.unwrap_or("NodePool.AL_START");
            let ov = get("fg").or_else(|| get("textColor")).or_else(|| get("color")).unwrap_or("0");
            push(
                code,
                gen_line,
                &format!("    val {} = Text.create(__kora_ctx, {}, {}, {}, {}, {}, {})", var, text_expr, type_role, color_role, max_lines, al, ov),
            );
        }
        "Icon" => {
            let sym = get("symbol").unwrap_or("Symbol.CIRCLE");
            let sz = get("size").or_else(|| get("width")).or_else(|| get("height")).map(ensure_f32_literal).unwrap_or_else(|| "24.0f".to_string());
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE_VARIANT");
            let ov = get("fg").or_else(|| get("textColor")).or_else(|| get("color")).unwrap_or("0");
            push(
                code,
                gen_line,
                &format!("    val {} = Icon.create(__kora_ctx, {}, {}, {}, {}, {}, null)", var, sym, sz, if filled { "true" } else { "false" }, color_role, ov),
            );
            handled_size = true;
        }
        "Button" => {
            let lbl = get("label").or_else(|| get("text")).unwrap_or("\"\"");
            let variant = match get("variant") {
                Some("tonal") => "Button.VARIANT_TONAL",
                Some("outlined") => "Button.VARIANT_OUTLINED",
                Some("text") => "Button.VARIANT_TEXT",
                Some("filled") => "Button.VARIANT_FILLED",
                _ => {
                    if tonal {
                        "Button.VARIANT_TONAL"
                    } else {
                        "Button.VARIANT_FILLED"
                    }
                }
            };
            let sz = get("size").map(map_button_size).unwrap_or("Md3eStyle.SIZE_S");
            let sym = get("symbol").unwrap_or("-1");
            let tsym = get("trailingSymbol").unwrap_or("-1");
            let clk = get("onClick").unwrap_or("null");
            push(
                code,
                gen_line,
                &format!("    val {} = Button.create(__kora_ctx, {}, {}, {}, {}, {}, Button.SHAPE_ROUND, {}, {})", var, lbl, variant, sz, sym, tsym, enabled_expr, clk),
            );
            handled_click = true;
        }
        "Chip" => {
            let lbl = get("label").or_else(|| get("text")).unwrap_or("\"\"");
            let sym = get("symbol").unwrap_or("-1");
            let sel = if filled || tonal { "true" } else { "false" };
            let clk = get("onClick").unwrap_or("null");
            push(
                code,
                gen_line,
                &format!("    val {} = Chip.filter(__kora_ctx, {}, {}, {}, {})", var, lbl, sel, sym, clk),
            );
            handled_click = true;
        }
        "Switch" => {
            let chk = get("checked").unwrap_or("false");
            let lbl = get("label").or_else(|| get("text")).unwrap_or("null");
            let clk = get("onClick").unwrap_or("null");
            push(
                code,
                gen_line,
                &format!("    val {} = Switch.create(__kora_ctx, {}, true, {}, {}, {})", var, chk, lbl, enabled_expr, clk),
            );
            if get("onClick").is_none() {
                for sn in state_names {
                    if references_ident(chk, sn) {
                        push(
                            code,
                            gen_line,
                            &format!("    Switch.bindSignal(__kora_ctx, {}, {})", var, sn),
                        );
                        break;
                    }
                }
            }
            handled_click = true;
        }
        "Divider" => {
            let ov = get("bg").or_else(|| get("color")).unwrap_or("0");
            push(code, gen_line, &format!("    val {} = Divider.horizontal(__kora_ctx, 1.0f, 0.0f, 0.0f, Md3eStyle.ROLE_OUTLINE_VARIANT, {})", var, ov));
        }
        "Badge" => {
            let lbl = get("label").or_else(|| get("text")).unwrap_or("\"\"");
            let (bg_role, fg_role) = if let Some(r) = get("role") {
                let bg = map_color_role(r);
                let fg = paired_on_role(r);
                (bg, fg)
            } else if tonal {
                ("Md3eStyle.ROLE_PRIMARY_CONTAINER", "Md3eStyle.ROLE_ON_PRIMARY_CONTAINER")
            } else {
                ("Md3eStyle.ROLE_ERROR", "Md3eStyle.ROLE_ON_ERROR")
            };
            let ov = get("bg").or_else(|| get("color")).unwrap_or("0");
            push(code, gen_line, &format!("    val {} = Badge.label(__kora_ctx, {}, {}, {}, {})", var, lbl, bg_role, fg_role, ov));
        }
        "Spacer" => {
            let h = get("height").map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let w = get("width").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let wt = get("weight").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            push(code, gen_line, &format!("    val {} = KoraLayout.spacer(__kora_ctx, {}, {}, {})", var, w, h, wt));
            handled_size = true;
        }
        "LinearWavyProgress" => {
            if let Some(prog) = get("progress") {
                push(
                    code,
                    gen_line,
                    &format!("    val {} = LinearWavyProgress.determinate(__kora_ctx, {}, false, Md3eStyle.ROLE_PRIMARY, Md3eStyle.ROLE_SECONDARY_CONTAINER)", var, ensure_f32_literal(prog)),
                );
            } else {
                push(
                    code,
                    gen_line,
                    &format!("    val {} = LinearWavyProgress.indeterminate(__kora_ctx, false, Md3eStyle.ROLE_PRIMARY, Md3eStyle.ROLE_SECONDARY_CONTAINER)", var),
                );
            }
        }
        "LoadingIndicator" => {
            let sz = get("size").or_else(|| get("width")).or_else(|| get("height")).map(ensure_f32_literal).unwrap_or_else(|| "48.0f".to_string());
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY");
            let ov = get("fg").or_else(|| get("color")).unwrap_or("0");
            if let Some(prog) = get("progress") {
                push(
                    code,
                    gen_line,
                    &format!("    val {} = LoadingIndicator.createDeterminate(__kora_ctx, {}, {}, {}, {})", var, ensure_f32_literal(prog), sz, color_role, ov),
                );
            } else {
                push(code, gen_line, &format!("    val {} = LoadingIndicator.create(__kora_ctx, {}, {}, {})", var, sz, color_role, ov));
            }
            handled_size = true;
        }
        _ => {
            push(code, gen_line, &format!("    val {} = __pool.alloc({})", var, spec.node_kind));
        }
    }

    // Apply optional override layout/visual properties not already passed into the widget factory.
    if !handled_spacing && let Some(sp) = spacing_expr {
        push(code, gen_line, &format!("    __pool.gap[{}] = __kora_ctx.dp({})", var, sp));
    }
    if !handled_padding && let Some(pad) = pad_expr {
        push(code, gen_line, &format!("    __pool.setPaddingAll({}, __kora_ctx.dp({}))", var, pad));
    }
    if !handled_size && (get("width").is_some() || get("height").is_some()) {
        let w = format_dim(get("width").unwrap_or("-1.0f"));
        let h = format_dim(get("height").unwrap_or("-1.0f"));
        push(code, gen_line, &format!("    __pool.setSize({}, {}, {})", var, w, h));
    }
    if node.kind != "Spacer" && let Some(wt) = get("weight") {
        push(code, gen_line, &format!("    KoraLayout.setWeight(__kora_ctx, {}, {})", var, ensure_f32_literal(wt)));
    }
    if !handled_corner && let Some(rad) = corner_expr {
        push(code, gen_line, &format!("    __pool.setCornerAll({}, __kora_ctx.dp({}))", var, rad));
    }
    if !handled_elev && let Some(elev) = elev_expr {
        push(code, gen_line, &format!("    __pool.elevation[{}] = __kora_ctx.dp({})", var, elev));
    }
    if let Some(shape) = get("shape") {
        push(code, gen_line, &format!("    __pool.shapeId[{}] = {}", var, shape));
    }
    if !handled_click && let Some(click) = get("onClick") {
        push(code, gen_line, &format!("    __pool.setFlag({}, NodePool.NF_CLICKABLE, true)", var));
        push(code, gen_line, &format!("    __pool.setClick({}, {})", var, click));
    }

    // Automatically wire surgical signal subscriptions when a property references a state signal.
    let mut subscribed: BTreeSet<&str> = BTreeSet::new();
    for p in &node.props {
        for sn in state_names {
            if !subscribed.contains(sn.as_str()) && references_ident(&p.val, sn) {
                subscribed.insert(sn.as_str());
                push(code, gen_line, &format!("    {}.subscribe({}, (NodePool.DF_DRAW | NodePool.DF_MEASURE))", sn, var));
            }
        }
    }

    let _ = parent_var;
    for child in &node.children {
        emit_node(child, Some(&var), state_names, next_id, code, mappings, gen_line);
    }
    if pushed_parent {
        push(code, gen_line, "    __kora_ctx.popParent()");
    }

    var
}

fn scan_md3e_imports(node: &WidgetNode, used_md3e: &mut BTreeSet<&'static str>, used_layout: &mut bool) {
    match node.kind.as_str() {
        "Surface" => { used_md3e.insert("Surface"); used_md3e.insert("Md3eStyle"); }
        "Card" => { used_md3e.insert("Card"); }
        "Column" | "Row" | "Box" | "Spacer" => { *used_layout = true; }
        "Text" => { used_md3e.insert("Text"); used_md3e.insert("Md3eStyle"); }
        "Icon" => { used_md3e.insert("Icon"); used_md3e.insert("Md3eStyle"); }
        "Button" => { used_md3e.insert("Button"); used_md3e.insert("Md3eStyle"); }
        "Chip" => { used_md3e.insert("Chip"); }
        "Switch" => { used_md3e.insert("Switch"); }
        "Divider" => { used_md3e.insert("Divider"); used_md3e.insert("Md3eStyle"); }
        "Badge" => { used_md3e.insert("Badge"); used_md3e.insert("Md3eStyle"); }
        "LinearWavyProgress" => { used_md3e.insert("LinearWavyProgress"); used_md3e.insert("Md3eStyle"); }
        "LoadingIndicator" => { used_md3e.insert("LoadingIndicator"); used_md3e.insert("Md3eStyle"); }
        _ => {}
    }
    if node.props.iter().any(|p| p.key == "weight") && node.kind != "Spacer" {
        *used_layout = true;
    }
    for c in &node.children {
        scan_md3e_imports(c, used_md3e, used_layout);
    }
}

fn map_type_role(style: &str) -> &'static str {
    match style.trim() {
        "displayLarge" => "Md3eStyle.TYPE_DISPLAY_LARGE",
        "displayMedium" => "Md3eStyle.TYPE_DISPLAY_MEDIUM",
        "displaySmall" => "Md3eStyle.TYPE_DISPLAY_SMALL",
        "headlineLarge" => "Md3eStyle.TYPE_HEADLINE_LARGE",
        "headlineMedium" => "Md3eStyle.TYPE_HEADLINE_MEDIUM",
        "headlineSmall" => "Md3eStyle.TYPE_HEADLINE_SMALL",
        "titleLarge" => "Md3eStyle.TYPE_TITLE_LARGE",
        "titleMedium" => "Md3eStyle.TYPE_TITLE_MEDIUM",
        "titleSmall" => "Md3eStyle.TYPE_TITLE_SMALL",
        "bodyLarge" => "Md3eStyle.TYPE_BODY_LARGE",
        "bodyMedium" => "Md3eStyle.TYPE_BODY_MEDIUM",
        "bodySmall" => "Md3eStyle.TYPE_BODY_SMALL",
        "labelLarge" => "Md3eStyle.TYPE_LABEL_LARGE",
        "labelMedium" => "Md3eStyle.TYPE_LABEL_MEDIUM",
        "labelSmall" => "Md3eStyle.TYPE_LABEL_SMALL",
        "displayLargeEmp" => "Md3eStyle.TYPE_DISPLAY_LARGE_EMP",
        "displayMediumEmp" => "Md3eStyle.TYPE_DISPLAY_MEDIUM_EMP",
        "displaySmallEmp" => "Md3eStyle.TYPE_DISPLAY_SMALL_EMP",
        "headlineLargeEmp" => "Md3eStyle.TYPE_HEADLINE_LARGE_EMP",
        "headlineMediumEmp" => "Md3eStyle.TYPE_HEADLINE_MEDIUM_EMP",
        "headlineSmallEmp" => "Md3eStyle.TYPE_HEADLINE_SMALL_EMP",
        "titleLargeEmp" => "Md3eStyle.TYPE_TITLE_LARGE_EMP",
        "titleMediumEmp" => "Md3eStyle.TYPE_TITLE_MEDIUM_EMP",
        "titleSmallEmp" => "Md3eStyle.TYPE_TITLE_SMALL_EMP",
        "bodyLargeEmp" => "Md3eStyle.TYPE_BODY_LARGE_EMP",
        "bodyMediumEmp" => "Md3eStyle.TYPE_BODY_MEDIUM_EMP",
        "bodySmallEmp" => "Md3eStyle.TYPE_BODY_SMALL_EMP",
        "labelLargeEmp" => "Md3eStyle.TYPE_LABEL_LARGE_EMP",
        "labelMediumEmp" => "Md3eStyle.TYPE_LABEL_MEDIUM_EMP",
        "labelSmallEmp" => "Md3eStyle.TYPE_LABEL_SMALL_EMP",
        _ => "Md3eStyle.TYPE_BODY_MEDIUM",
    }
}

fn map_color_role(role: &str) -> &'static str {
    match role.trim() {
        "primary" => "Md3eStyle.ROLE_PRIMARY",
        "onPrimary" => "Md3eStyle.ROLE_ON_PRIMARY",
        "primaryContainer" => "Md3eStyle.ROLE_PRIMARY_CONTAINER",
        "onPrimaryContainer" => "Md3eStyle.ROLE_ON_PRIMARY_CONTAINER",
        "secondary" => "Md3eStyle.ROLE_SECONDARY",
        "onSecondary" => "Md3eStyle.ROLE_ON_SECONDARY",
        "secondaryContainer" => "Md3eStyle.ROLE_SECONDARY_CONTAINER",
        "onSecondaryContainer" => "Md3eStyle.ROLE_ON_SECONDARY_CONTAINER",
        "tertiary" => "Md3eStyle.ROLE_TERTIARY",
        "onTertiary" => "Md3eStyle.ROLE_ON_TERTIARY",
        "tertiaryContainer" => "Md3eStyle.ROLE_TERTIARY_CONTAINER",
        "onTertiaryContainer" => "Md3eStyle.ROLE_ON_TERTIARY_CONTAINER",
        "background" => "Md3eStyle.ROLE_BACKGROUND",
        "onBackground" => "Md3eStyle.ROLE_ON_BACKGROUND",
        "surface" => "Md3eStyle.ROLE_SURFACE",
        "onSurface" => "Md3eStyle.ROLE_ON_SURFACE",
        "onSurfaceVariant" => "Md3eStyle.ROLE_ON_SURFACE_VARIANT",
        "surfaceContainerLowest" => "Md3eStyle.ROLE_SURFACE_CONTAINER_LOWEST",
        "surfaceContainerLow" => "Md3eStyle.ROLE_SURFACE_CONTAINER_LOW",
        "surfaceContainer" => "Md3eStyle.ROLE_SURFACE_CONTAINER",
        "surfaceContainerHigh" => "Md3eStyle.ROLE_SURFACE_CONTAINER_HIGH",
        "surfaceContainerHighest" => "Md3eStyle.ROLE_SURFACE_CONTAINER_HIGHEST",
        "inverseSurface" => "Md3eStyle.ROLE_INVERSE_SURFACE",
        "inverseOnSurface" => "Md3eStyle.ROLE_INVERSE_ON_SURFACE",
        "error" => "Md3eStyle.ROLE_ERROR",
        "onError" => "Md3eStyle.ROLE_ON_ERROR",
        "errorContainer" => "Md3eStyle.ROLE_ERROR_CONTAINER",
        "onErrorContainer" => "Md3eStyle.ROLE_ON_ERROR_CONTAINER",
        "outline" => "Md3eStyle.ROLE_OUTLINE",
        "outlineVariant" => "Md3eStyle.ROLE_OUTLINE_VARIANT",
        _ => "Md3eStyle.ROLE_ON_SURFACE",
    }
}

fn paired_on_role(bg_role: &str) -> &'static str {
    match bg_role.trim() {
        "primary" => "Md3eStyle.ROLE_ON_PRIMARY",
        "primaryContainer" => "Md3eStyle.ROLE_ON_PRIMARY_CONTAINER",
        "secondary" => "Md3eStyle.ROLE_ON_SECONDARY",
        "secondaryContainer" => "Md3eStyle.ROLE_ON_SECONDARY_CONTAINER",
        "tertiary" => "Md3eStyle.ROLE_ON_TERTIARY",
        "tertiaryContainer" => "Md3eStyle.ROLE_ON_TERTIARY_CONTAINER",
        "error" => "Md3eStyle.ROLE_ON_ERROR",
        "errorContainer" => "Md3eStyle.ROLE_ON_ERROR_CONTAINER",
        "inverseSurface" => "Md3eStyle.ROLE_INVERSE_ON_SURFACE",
        _ => "Md3eStyle.ROLE_ON_SURFACE",
    }
}

fn map_align(align: &str) -> &'static str {
    match align.trim() {
        "center" => "NodePool.AL_CENTER",
        "end" => "NodePool.AL_END",
        "stretch" => "NodePool.AL_STRETCH",
        "spaceBetween" => "NodePool.AL_SPACE_BETWEEN",
        _ => "NodePool.AL_START",
    }
}

fn map_button_size(sz: &str) -> &'static str {
    match sz.trim() {
        "xs" | "XS" => "Md3eStyle.SIZE_XS",
        "m" | "M" => "Md3eStyle.SIZE_M",
        "l" | "L" => "Md3eStyle.SIZE_L",
        "xl" | "XL" => "Md3eStyle.SIZE_XL",
        _ => "Md3eStyle.SIZE_S",
    }
}

fn format_card_dim(raw: &str) -> String {
    let t = raw.trim();
    if t == "-1" || t == "-1.0" || t == "-1.0f" || t == "wrap" {
        "-1.0f".to_string()
    } else if t == "-2" || t == "-2.0" || t == "-2.0f" || t == "fill" || t == "match" {
        "-2.0f".to_string()
    } else {
        ensure_f32_literal(t)
    }
}

fn format_dim(raw: &str) -> String {
    let t = raw.trim();
    if t == "-1" || t == "-1.0" || t == "-1.0f" || t == "wrap" {
        "-1.0f".to_string()
    } else if t == "-2" || t == "-2.0" || t == "-2.0f" || t == "fill" || t == "match" {
        "-2.0f".to_string()
    } else {
        format!("__kora_ctx.dp({})", ensure_f32_literal(t))
    }
}

fn ensure_f32_literal(raw: &str) -> String {
    let t = raw.trim();
    if t.parse::<i64>().is_ok() {
        format!("{}.0f", t)
    } else if t.parse::<f64>().is_ok() && !t.ends_with('f') && !t.ends_with('F') {
        format!("{}f", t)
    } else {
        t.to_string()
    }
}

fn extract_shape_const(val: &str) -> Option<&str> {
    let t = val.trim();
    if t.starts_with("SHAPE_") && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Some(t)
    } else {
        None
    }
}

#[allow(dead_code)]
fn quote_if_bare(s: &str) -> String {
    let t = s.trim();
    if t.starts_with('"') && t.ends_with('"') {
        t.to_string()
    } else {
        format!("\"{}\"", escape_str(t))
    }
}

#[allow(dead_code)]
fn escape_str(s: &str) -> String {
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

fn validate_ident(s: &str, what: &str, line_no: u64) -> Result<(), String> {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return Err(format!("Missing {} at line {}", what, line_no));
    };
    if !first.is_ascii_alphabetic() && first != '_' {
        return Err(format!("Invalid {} '{}' at line {}", what, s, line_no));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("Invalid {} '{}' at line {} (GL-26 identifiers cannot contain '$' or punctuation)", what, s, line_no));
    }
    Ok(())
}

fn split_top_level_commas(s: &str, line_no: u64) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;

    for ch in s.chars() {
        if escape {
            cur.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' && in_str {
            cur.push(ch);
            escape = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            cur.push(ch);
            continue;
        }
        if !in_str {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth < 0 {
                        return Err(format!("Unmatched closing delimiter at line {}", line_no));
                    }
                }
                ',' if depth == 0 => {
                    out.push(std::mem::take(&mut cur));
                    continue;
                }
                _ => {}
            }
        }
        cur.push(ch);
    }

    if in_str {
        return Err(format!("Unterminated string literal at line {}", line_no));
    }
    if depth != 0 {
        return Err(format!("Unclosed delimiter in argument list at line {}", line_no));
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    Ok(out)
}

fn split_top_level_eq(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    let bytes = s.as_bytes();
    for (i, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_str {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if !in_str {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                '=' if depth == 0 => {
                    // Reject `==`, `!=`, `<=`, `>=`.
                    let prev = if i > 0 { bytes[i - 1] } else { 0 };
                    let next = bytes.get(i + 1).copied().unwrap_or(0);
                    if prev == b'!' || prev == b'<' || prev == b'>' || prev == b'=' || next == b'=' {
                        continue;
                    }
                    return Some((&s[..i], &s[i + 1..]));
                }
                _ => {}
            }
        }
    }
    None
}

fn references_ident(expr: &str, ident: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = expr[start..].find(ident) {
        let idx = start + rel;
        let end = idx + ident.len();
        let left_ok = expr[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        let right_ok = expr[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        if left_ok && right_ok {
            return true;
        }
        start = idx + ident.len().max(1);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbor::decode;

    #[test]
    fn maps_nested_kora_component_with_state_and_mappings() {
        let src = r#"package kora.catalog
# Demo banner component
@kora_preview(name="Catalog Banner")
component CatalogBanner(title: String):
    state expanded: bool = false
    Surface(tonal=true, corner=24, elevation=2):
        Column(spacing=12, padding=16):
            Row(spacing=8):
                Icon(symbol=Symbol.WAND_STARS, filled=true, color=0xFF6750A4)
                Text(title, style=headlineSmall)
                Badge("MD3e")
            Divider()
            Spacer(8)
            Button("Explore", tonal=true, onClick=toggleFn)
            Switch(checked=expanded.get(), label="Details")
            LinearWavyProgress(0.65f)
            LoadingIndicator()
"#;
        let res = map_kora_file("CatalogBanner.kora", src, true).expect("map failed");
        assert!(res.code.contains("package kora.catalog"));
        assert!(res.code.contains("import:\n    kora:\n        core: KoraContext, NodePool, SignalBool\n        gfx: Symbol\n        layout.KoraLayout\n        md3e:"));
        assert!(res.code.contains("SignalBool"));
        assert!(res.code.contains("expanded.bindContext(__kora_ctx)"));
        assert!(res.code.contains("expanded.subscribe("));
        assert!(res.code.contains("(NodePool.DF_DRAW | NodePool.DF_MEASURE)"));
        assert!(res.code.contains("@kora_component"));
        assert!(res.code.contains("fn CatalogBanner(title: String) -> i32:"));
        assert!(res.code.contains("Surface.create("));
        assert!(res.code.contains("Md3eStyle.ROLE_SURFACE_CONTAINER"));
        assert!(res.code.contains("KoraLayout.column("));
        assert!(res.code.contains("KoraLayout.row("));
        assert!(res.code.contains("Icon.create("));
        assert!(res.code.contains("Text.create("));
        assert!(res.code.contains("Divider.horizontal("));
        assert!(res.code.contains("KoraLayout.spacer("));
        assert!(res.code.contains("Button.create("));
        assert!(res.code.contains("Switch.create("));
        assert!(res.code.contains("LinearWavyProgress.determinate("));
        assert!(res.code.contains("LoadingIndicator.create("));
        assert!(res.code.contains("layout.KoraLayout"));
        assert!(res.code.contains("md3e:"));
        assert!(!res.code.contains("__composer"));
        assert!(!res.code.contains("__changed"));
        assert!(!res.code.contains("SlotTable"));
        assert!(res.diagnostics.is_empty());
        assert!(res.mappings.len() >= 10);

        let cbor = res.to_cbor();
        let v = decode(&cbor).unwrap();
        assert_eq!(v.get_str("code"), Some(res.code.as_str()));
        let maps = v.get_array("mappings").unwrap();
        assert_eq!(maps.len(), res.mappings.len());
    }

    #[test]
    fn emits_borderless_2026_defaults_and_extended_props() {
        let src = r#"package kora.catalog
@kora_error_boundary
component ModernCard(title: String):
    Card(width=fill, padding=20):
        Column(gap=10, align=center):
            Badge("Expressive", role=primaryContainer)
            Text(title, style=titleMediumEmp, role=onSurface, align=center, maxLines=2)
            Icon(symbol=Symbol.WAND_STARS, size=28, filled=true, role=primary)
            LoadingIndicator(progress=0.72f, size=44, role=primary)
            Row(gap=8, align=spaceBetween, width=fill):
                Button("Go", variant=tonal, size=xs, symbol=Symbol.ARROW_FORWARD, weight=1.0f)
                Spacer(width=4, height=4, weight=0.5f)
"#;
        let res = map_kora_file("ModernCard.kora", src, true).expect("map failed");
        assert!(res.code.contains("@kora_error_boundary"));
        assert!(res.code.contains("Card.create(__kora_ctx, Card.VARIANT_FILLED, 20.0f, 24.0f, null, false, -2.0f, -1.0f, null)"));
        assert!(res.code.contains("Badge.label(__kora_ctx, \"Expressive\", Md3eStyle.ROLE_PRIMARY_CONTAINER, Md3eStyle.ROLE_ON_PRIMARY_CONTAINER, 0)"));
        assert!(res.code.contains("Md3eStyle.TYPE_TITLE_MEDIUM_EMP"));
        assert!(res.code.contains("2, NodePool.AL_CENTER, 0)"));
        assert!(res.code.contains("LoadingIndicator.createDeterminate(__kora_ctx, 0.72f, 44.0f, Md3eStyle.ROLE_PRIMARY, 0)"));
        assert!(res.code.contains("Button.VARIANT_TONAL, Md3eStyle.SIZE_XS"));
        assert!(res.code.contains("KoraLayout.setWeight(__kora_ctx,"));
        assert!(res.code.contains("KoraLayout.spacer(__kora_ctx, 4.0f, 4.0f, 0.5f)"));
        assert!(res.diagnostics.is_empty());
    }

    #[test]
    fn emits_kora003_for_md2_and_unknown_symbol() {
        let src = r#"component BadIcons():
    Column(spacing=4):
        Icon(symbol=Symbol.TOTALLY_NOT_REAL)
        Icon(symbol=Icons.Default.Home)
"#;
        let res = map_kora_file("BadIcons.kora", src, true).expect("should warn, not fail");
        assert_eq!(res.diagnostics.len(), 2);
        let d0 = decode(&res.diagnostics[0]).unwrap();
        let d1 = decode(&res.diagnostics[1]).unwrap();
        assert_eq!(d0.get_str("code"), Some("KORA003"));
        assert_eq!(d0.get_str("level"), Some("warning"));
        assert_eq!(d1.get_str("code"), Some("KORA003"));
        assert!(d1.get_str("message").unwrap().contains("MD2"));
    }

    #[test]
    fn rejects_invalid_syntax_and_leaf_children() {
        assert!(map_kora_file("a.kora", "", false).is_err());
        assert!(map_kora_file("b.kora", "component X:\n\tColumn()\n", false).is_err());
        assert!(map_kora_file("c.kora", "component X:\n    Bogus()\n", false).is_err());
        assert!(map_kora_file("d.kora", "component X:\n    Text(\"hi\"):\n        Spacer(4)\n", false).is_err());
        assert!(map_kora_file("e.kora", "component X:\n    state n: HashMap = null\n", false).is_err());
        assert!(map_kora_file("f.kora", "component X:\n    Text(\"hi\", bogusProp=1)\n", false).is_err());
        assert!(map_kora_file("g.kora", "component bad$name:\n    Spacer(4)\n", false).is_err());
    }
}
