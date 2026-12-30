//! DSL-level diagnostics with Levenshtein fuzzy quick-fixes (KORA003, KORA008, KORA011).

use crate::cbor::{DiagBuilder, QuickFix};
use crate::dsl::lexer::{extract_hex_colors, extract_symbol_refs};
use crate::dsl::registry::{
    ALIGN_VALUES, BUTTON_VARIANTS, CARD_VARIANTS, CHIP_VARIANTS, ICON_BUTTON_VARIANTS,
    SHAPE_VALUES, SIZE_VALUES, WidgetDef,
};
use crate::fuzzy::{nearest_color_token, suggest_closest, suggest_symbol, suggest_top};
use crate::symbols::{
    COLOR_ROLES, KNOWN_SYMBOLS, TYPE_ROLES, is_known_symbol, is_md2_icon_ref,
    lookup_color_role, lookup_md2_replacement, lookup_type_role,
};

pub fn check_prop_value_diags(
    path: &str,
    line_no: u64,
    col: u64,
    widget: &WidgetDef,
    key: &str,
    val: &str,
    strict_tokens: bool,
    strict_ripples: bool,
    diags: &mut Vec<Vec<u8>>,
) {
    let end_col = col.saturating_add(val.len().max(1) as u64);

    // KORA003: Deprecated MD2 icon references + fuzzy replacement quick-fix.
    if is_md2_icon_ref(val) {
        let mut b = DiagBuilder::new(
            "warning",
            "KORA003",
            path,
            line_no,
            col,
            format!("Deprecated MD2 icon reference '{}' in .kora template", val),
        )
        .end_col(end_col)
        .help("Migrate to `Symbol.*` (Material Symbols Rounded) from `kora.gfx`");
        if let Some(rep) = lookup_md2_replacement(val) {
            let full = format!("Symbol.{}", rep);
            b = b.fix(QuickFix::replace(
                format!("Replace with {}", full),
                line_no,
                col,
                line_no,
                end_col,
                full,
            ));
        }
        diags.push(b.encode());
    } else if strict_tokens {
        // Check every `Symbol.FOO` reference in real code position.
        for (sym_name, offset) in extract_symbol_refs(val) {
            if !is_known_symbol(&sym_name) {
                let s_col = col.saturating_add(offset as u64);
                let s_end = s_col.saturating_add(("Symbol.".len() + sym_name.len()) as u64);
                let suggestions = suggest_symbol(&sym_name, KNOWN_SYMBOLS, 3);
                let help = if suggestions.is_empty() {
                    "Verify the icon name against `kora.gfx.Symbol`".to_string()
                } else {
                    format!(
                        "Did you mean {}?",
                        suggestions
                            .iter()
                            .map(|s| format!("`Symbol.{}`", s))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let mut b = DiagBuilder::new(
                    "warning",
                    "KORA003",
                    path,
                    line_no,
                    s_col,
                    format!("Unknown Material Symbols Rounded constant 'Symbol.{}'", sym_name),
                )
                .end_col(s_end)
                .help(help);
                for s in suggestions {
                    let repl = format!("Symbol.{}", s);
                    b = b.fix(QuickFix::replace(
                        format!("Replace with {}", repl),
                        line_no,
                        s_col,
                        line_no,
                        s_end,
                        repl,
                    ));
                }
                diags.push(b.encode());
            }
        }
    }

    // KORA003: Validate enum props (`role`, `bgRole`, `strokeRole`, `trackRole`, `style`, `align`, `mainAlign`, `crossAlign`, `size`, `variant`, `shape`).
    if strict_tokens {
        match key {
            "role" | "bgRole" | "strokeRole" | "trackRole" if is_bare_enum(val) => {
                if lookup_color_role(val).is_none() {
                    let names: Vec<&str> = COLOR_ROLES.iter().map(|r| r.dsl_name).collect();
                    push_enum_typo(path, line_no, col, key, val, &names, "color role", diags);
                }
            }
            "style" if is_bare_enum(val) => {
                if lookup_type_role(val).is_none() {
                    let names: Vec<&str> = TYPE_ROLES.iter().map(|(k, _)| *k).collect();
                    push_enum_typo(path, line_no, col, key, val, &names, "typography style", diags);
                }
            }
            "align" | "mainAlign" | "crossAlign" if is_bare_enum(val) => {
                if !ALIGN_VALUES.contains(&val.trim()) {
                    push_enum_typo(path, line_no, col, key, val, ALIGN_VALUES, "alignment", diags);
                }
            }
            "size" if matches!(widget.name, "Button" | "ToggleButton" | "IconButton" | "IconToggleButton" | "ButtonGroup" | "VerticalButtonGroup" | "SplitButton" | "Fab" | "ExtendedFab") && is_bare_enum(val) => {
                if !SIZE_VALUES.contains(&val.trim()) {
                    push_enum_typo(path, line_no, col, key, val, SIZE_VALUES, "size token", diags);
                }
            }
            "variant" if is_bare_enum(val) => {
                let allowed: Option<&[&str]> = match widget.name {
                    "Button" | "ToggleButton" | "SplitButton" => Some(BUTTON_VARIANTS),
                    "IconButton" | "IconToggleButton" => Some(ICON_BUTTON_VARIANTS),
                    "Card" => Some(CARD_VARIANTS),
                    "Chip" => Some(CHIP_VARIANTS),
                    _ => None,
                };
                if let Some(list) = allowed
                    && !list.contains(&val.trim())
                {
                    push_enum_typo(path, line_no, col, key, val, list, "widget variant", diags);
                }
            }
            "shape" if matches!(widget.name, "Button" | "ToggleButton") && is_bare_enum(val) => {
                if !SHAPE_VALUES.contains(&val.trim()) {
                    push_enum_typo(path, line_no, col, key, val, SHAPE_VALUES, "button shape", diags);
                }
            }
            _ => {}
        }

        // KORA011: Hardcoded ARGB color literals outside `kora.tokens`.
        for (argb, raw_hex, offset) in extract_hex_colors(val) {
            let (tok_name, tok_expr, _) = nearest_color_token(argb);
            let h_col = col.saturating_add(offset as u64);
            let h_end = h_col.saturating_add(raw_hex.len() as u64);
            let mut b = DiagBuilder::new(
                "warning",
                "KORA011",
                path,
                line_no,
                h_col,
                format!(
                    "Hardcoded color literal '{}' bypasses dynamic MD3e theming (nearest token: `{}`)",
                    raw_hex, tok_name
                ),
            )
            .end_col(h_end)
            .help(format!("Prefer semantic `role={}` or `__kora_ctx.{}`", tok_name, tok_expr));
            if matches!(key, "bg" | "fg" | "color" | "textColor" | "borderColor") {
                b = b.fix(QuickFix::replace(
                    format!("Use __kora_ctx.{}", tok_expr),
                    line_no,
                    h_col,
                    line_no,
                    h_end,
                    format!("__kora_ctx.{}", tok_expr),
                ));
            }
            diags.push(b.encode());
        }
    }

    // KORA008: Ripple overuse lint on static non-interactive containers.
    if strict_ripples && key == "ripple" && val.trim() == "true" {
        if matches!(widget.name, "Surface" | "Card" | "Column" | "Row" | "Box") {
            diags.push(
                DiagBuilder::new(
                    "warning",
                    "KORA008",
                    path,
                    line_no,
                    col,
                    format!(
                        "`ripple=true` on '{}' without click interaction adds unnecessary ripple overhead",
                        widget.name
                    ),
                )
                .end_col(end_col)
                .help("Attach `onClick=...` or remove `ripple=true` to keep static containers lightweight")
                .encode(),
            );
        }
    }
}

pub fn check_unknown_prop(
    path: &str,
    line_no: u64,
    col: u64,
    widget: &WidgetDef,
    key: &str,
    diags: &mut Vec<Vec<u8>>,
) {
    let end_col = col.saturating_add(key.len().max(1) as u64);
    let suggestions = suggest_top(key, widget.allowed_props, 4, 2);
    let extra_hint = if widget.name == "Card" && matches!(key, "role" | "bg" | "color" | "elevation") {
        " Use `Surface(role=..., bg=..., elevation=...)` for custom colors/elevation.".to_string()
    } else if matches!(widget.name, "Button" | "Chip" | "Switch")
        && matches!(key, "bg" | "fg" | "color" | "textColor" | "role")
    {
        format!(" `{}` uses MD3e variant/theme tokens directly.", widget.name)
    } else {
        String::new()
    };
    let help = if suggestions.is_empty() {
        format!("Supported properties on `{}`: {}{}", widget.name, widget.allowed_props.join(", "), extra_hint)
    } else {
        format!("Did you mean {}?{}", suggestions.iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>().join(", "), extra_hint)
    };
    let mut b = DiagBuilder::new(
        "warning",
        "KORA003",
        path,
        line_no,
        col,
        format!("Unsupported property '{}' on widget '{}'", key, widget.name),
    )
    .end_col(end_col)
    .help(help);
    for s in suggestions {
        b = b.fix(QuickFix::replace(
            format!("Rename to '{}'", s),
            line_no,
            col,
            line_no,
            end_col,
            s,
        ));
    }
    diags.push(b.encode());
}

pub fn check_nested_ripple_diag(
    path: &str,
    line_no: u64,
    col: u64,
    widget_name: &str,
    strict_ripples: bool,
    diags: &mut Vec<Vec<u8>>,
) {
    if !strict_ripples {
        return;
    }
    diags.push(
        DiagBuilder::new(
            "warning",
            "KORA008",
            path,
            line_no,
            col,
            format!(
                "Nested interactive ripple inside '{}': child interactive widgets may produce overlapping ripples",
                widget_name
            ),
        )
        .span_len(widget_name.len())
        .help("Disable `ripple=false` on the outer container or move click handling to the specific child")
        .encode(),
    );
}

pub fn check_unknown_widget_diag(
    path: &str,
    line_no: u64,
    col: u64,
    kind: &str,
    all_widgets: &[&str],
) -> Vec<u8> {
    let sug = suggest_closest(kind, all_widgets);
    let mut b = DiagBuilder::new(
        "error",
        "KORA003",
        path,
        line_no,
        col,
        format!("Unsupported .kora widget '{}'", kind),
    )
    .span_len(kind.len());
    if let Some(s) = sug {
        b = b
            .help(format!("Did you mean `{}`?", s))
            .fix(QuickFix::replace(
                format!("Replace with '{}'", s),
                line_no,
                col,
                line_no,
                col.saturating_add(kind.len() as u64),
                s,
            ));
    } else {
        b = b.help("Define it as a `@kora_component` or use a built-in MD3e/layout widget");
    }
    b.encode()
}

fn push_enum_typo(
    path: &str,
    line_no: u64,
    col: u64,
    key: &str,
    val: &str,
    allowed: &[&str],
    kind_label: &str,
    diags: &mut Vec<Vec<u8>>,
) {
    let end_col = col.saturating_add(val.len().max(1) as u64);
    let sugs = suggest_top(val.trim(), allowed, 4, 2);
    let help = if sugs.is_empty() {
        format!("Expected a valid {} for `{}={}`", kind_label, key, val)
    } else {
        format!(
            "Did you mean {}?",
            sugs.iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>().join(", ")
        )
    };
    let mut b = DiagBuilder::new(
        "warning",
        "KORA003",
        path,
        line_no,
        col,
        format!("Unknown {} '{}' for property '{}'", kind_label, val, key),
    )
    .end_col(end_col)
    .help(help);
    for s in sugs {
        b = b.fix(QuickFix::replace(
            format!("Replace with '{}'", s),
            line_no,
            col,
            line_no,
            end_col,
            s,
        ));
    }
    diags.push(b.encode());
}

fn is_bare_enum(val: &str) -> bool {
    let t = val.trim();
    !t.is_empty()
        && !t.contains('.')
        && !t.contains('(')
        && !t.starts_with('"')
        && !t.starts_with("0x")
        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
