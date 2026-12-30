//! Multi-error recovery parser for `.kora` declarative templates.
//!
//! Supports:
//! - multiline calls/headers (joined by `lexer::scan_logical_lines`)
//! - `state`, `derived`, `val`, `var` declarations
//! - `if` / `elif` / `else`, `for`, `when` control flow
//! - inline & block event lambdas (`onClick: count.set(count.get() + 1)` or indented block)
//! - two-way bindings (`checked <=> expanded`, `value <=> sliderVal`, `text <=> queryState`)
//! - custom component calls (same-file components + explicitly imported PascalCase symbols)
//! - named `slot name:` blocks inside container/component calls

use std::collections::BTreeSet;

use crate::cbor::DiagBuilder;
use crate::dsl::ast::{
    AttrDecl, ComponentDecl, DerivedDecl, EventHandler, KoraFile, Prop, StateDecl, Stmt,
    WidgetNode, computed_for_type, signal_ctor_for_type,
};
use crate::dsl::diagnostics::{
    check_nested_ripple_diag, check_prop_value_diags, check_unknown_prop,
    check_unknown_widget_diag,
};
use crate::dsl::lexer::{
    LogicalLine, is_valid_ident, scan_logical_lines, split_arrow, split_call_head,
    split_top_level_colon, split_top_level_commas, split_top_level_eq, split_two_way,
    validate_ident,
};
use crate::dsl::registry::{all_widget_names, is_event_key, lookup_widget};
use crate::symbols::is_md2_icon_ref;

pub struct ParseOutput {
    pub file: KoraFile,
    pub diagnostics: Vec<Vec<u8>>,
    pub hard_errors: Vec<String>,
}

struct ParseCtx<'a> {
    path: &'a str,
    strict_tokens: bool,
    strict_ripples: bool,
    known_custom: BTreeSet<String>,
    all_widget_names: Vec<&'static str>,
    diagnostics: Vec<Vec<u8>>,
    hard_errors: Vec<String>,
}

impl<'a> ParseCtx<'a> {
    fn hard_err(&mut self, code: &'static str, line: u64, col: u64, msg: String, help: Option<&str>) {
        let mut b = DiagBuilder::new("error", code, self.path, line, col, msg.clone());
        if let Some(h) = help {
            b = b.help(h);
        }
        self.diagnostics.push(b.encode());
        self.hard_errors.push(msg);
    }
}

pub fn parse_kora_file(path: &str, text: &str, strict_tokens: bool, strict_ripples: bool) -> ParseOutput {
    let (lines, lex_errs) = scan_logical_lines(text);
    let mut ctx = ParseCtx {
        path,
        strict_tokens,
        strict_ripples,
        known_custom: BTreeSet::new(),
        all_widget_names: all_widget_names(),
        diagnostics: Vec::new(),
        hard_errors: Vec::new(),
    };

    for (ln, col, msg) in lex_errs {
        ctx.hard_err("KORA003", ln, col, msg, Some("Fix syntax in `.kora` file"));
    }

    // Pre-scan declared component names and imported PascalCase names so forward calls resolve.
    for ll in &lines {
        if ll.indent == 0 {
            if let Some(rest) = ll.text.strip_prefix("component ") {
                if let Some(name) = rest
                    .split(|c: char| c == '(' || c == ':' || c.is_whitespace())
                    .next()
                    .filter(|s| is_valid_ident(s))
                {
                    ctx.known_custom.insert(name.to_string());
                }
            } else if ll.text.starts_with("import ") {
                if let Some(rhs) = ll.text.split_once(':').map(|(_, r)| r) {
                    for part in rhs.split(',') {
                        let name = part.trim();
                        if !name.is_empty() && name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                            ctx.known_custom.insert(name.to_string());
                        }
                    }
                } else if let Some(last) = ll.text.strip_prefix("import ").and_then(|s| s.trim().rsplit('.').next()) {
                    if last.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                        ctx.known_custom.insert(last.to_string());
                    }
                }
            }
        }
    }

    let mut package: Option<String> = None;
    let mut imports: Vec<(String, u64)> = Vec::new();
    let mut pending_attrs: Vec<AttrDecl> = Vec::new();
    let mut components: Vec<ComponentDecl> = Vec::new();

    let mut pos = 0usize;
    while pos < lines.len() {
        let ll = &lines[pos];
        if ll.indent != 0 {
            ctx.hard_err(
                "KORA003",
                ll.line_no,
                ll.col,
                format!("Unexpected indentation at line {}: '{}'", ll.line_no, ll.text),
                Some("Top-level directives (`package`, `import`, `@attr`, `component`) must start at column 1"),
            );
            pos += 1;
            continue;
        }
        if let Some(pkg) = ll.text.strip_prefix("package ") {
            package = Some(pkg.trim().to_string());
            pos += 1;
        } else if ll.text.starts_with("import ") {
            let imp = ll.text.clone();
            if is_md2_icon_ref(&imp) {
                ctx.diagnostics.push(
                    DiagBuilder::new(
                        "warning",
                        "KORA003",
                        path,
                        ll.line_no,
                        1,
                        format!("Deprecated MD2 icon import '{}' in .kora file", imp),
                    )
                    .help("Use `import kora.gfx: Symbol` (Material Symbols Rounded) instead")
                    .encode(),
                );
            }
            imports.push((imp, ll.line_no));
            pos += 1;
        } else if ll.text.starts_with('@') {
            let attr_name = ll
                .text
                .trim_start_matches('@')
                .split('(')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if attr_name.is_empty() {
                ctx.hard_err(
                    "KORA003",
                    ll.line_no,
                    ll.col,
                    format!("Invalid attribute syntax at line {}: '{}'", ll.line_no, ll.text),
                    None,
                );
            } else {
                pending_attrs.push(AttrDecl {
                    raw: ll.text.clone(),
                    name: attr_name,
                    src_line: ll.line_no,
                    src_col: ll.col,
                });
            }
            pos += 1;
        } else if let Some(rest) = ll.text.strip_prefix("component ") {
            let line_no = ll.line_no;
            let col = ll.col;
            let attrs = std::mem::take(&mut pending_attrs);
            match parse_component_header(rest, line_no) {
                Ok((name, params)) => {
                    pos += 1;
                    let body = if pos < lines.len() && lines[pos].indent > 0 {
                        let body_indent = lines[pos].indent;
                        parse_block(&lines, &mut pos, body_indent, false, &mut ctx)
                    } else {
                        Vec::new()
                    };
                    components.push(ComponentDecl {
                        name,
                        params,
                        attrs,
                        body,
                        src_line: line_no,
                        src_col: col,
                    });
                }
                Err(msg) => {
                    ctx.hard_err("KORA003", line_no, col, msg, Some("Syntax: `component Name(arg: Type):`"));
                    pos += 1;
                }
            }
        } else {
            ctx.hard_err(
                "KORA003",
                ll.line_no,
                ll.col,
                format!("Unsupported top-level .kora directive at line {}: '{}'", ll.line_no, ll.text),
                Some("Expected `package`, `import`, `@attr`, or `component`"),
            );
            pos += 1;
        }
    }

    if !pending_attrs.is_empty() {
        let first = &pending_attrs[0];
        ctx.hard_err(
            "KORA003",
            first.src_line,
            first.src_col,
            format!("Dangling attribute '{}' at line {} with no following component", first.raw, first.src_line),
            None,
        );
    }

    if components.is_empty() && ctx.hard_errors.is_empty() {
        ctx.hard_err(
            "KORA003",
            1,
            1,
            "Empty .kora file: expected at least one `component` declaration".to_string(),
            None,
        );
    }

    ParseOutput {
        file: KoraFile {
            package,
            imports,
            components,
        },
        diagnostics: ctx.diagnostics,
        hard_errors: ctx.hard_errors,
    }
}

fn parse_component_header(rest: &str, line_no: u64) -> Result<(String, String), String> {
    let trimmed = rest.trim();
    let Some(no_colon) = trimmed.strip_suffix(':') else {
        return Err(format!("Component declaration at line {} must end with ':'", line_no));
    };
    let head = no_colon.trim();
    if let Some((name, params)) = split_call_head(head) {
        validate_ident(name, "component name", line_no)?;
        Ok((name.to_string(), params.trim().to_string()))
    } else if head.contains('(') {
        Err(format!("Unclosed parameter list in component declaration at line {}", line_no))
    } else {
        validate_ident(head, "component name", line_no)?;
        Ok((head.to_string(), String::new()))
    }
}

fn parse_block(
    lines: &[LogicalLine],
    pos: &mut usize,
    block_indent: usize,
    inside_interactive: bool,
    ctx: &mut ParseCtx<'_>,
) -> Vec<Stmt> {
    let mut stmts = Vec::new();
    while *pos < lines.len() && lines[*pos].indent >= block_indent {
        let ll = &lines[*pos];
        if ll.indent != block_indent {
            ctx.hard_err(
                "KORA003",
                ll.line_no,
                ll.col,
                format!(
                    "Unexpected indentation at line {} (expected {} spaces, got {}): '{}'",
                    ll.line_no, block_indent, ll.indent, ll.text
                ),
                None,
            );
            *pos += 1;
            continue;
        }
        let t = ll.text.as_str();
        if let Some(rest) = t.strip_prefix("state ") {
            match parse_state_decl(rest, ll.line_no, ll.col) {
                Ok(st) => stmts.push(Stmt::State(st)),
                Err(msg) => ctx.hard_err("KORA003", ll.line_no, ll.col, msg, None),
            }
            *pos += 1;
        } else if let Some(rest) = t.strip_prefix("derived ") {
            match parse_derived_decl(rest, ll.line_no, ll.col) {
                Ok(dv) => stmts.push(Stmt::Derived(dv)),
                Err(msg) => ctx.hard_err("KORA003", ll.line_no, ll.col, msg, None),
            }
            *pos += 1;
        } else if let Some(rest) = t.strip_prefix("val ") {
            match parse_local_decl(rest, false, ll.line_no, ll.col) {
                Ok(st) => stmts.push(st),
                Err(msg) => ctx.hard_err("KORA003", ll.line_no, ll.col, msg, None),
            }
            *pos += 1;
        } else if let Some(rest) = t.strip_prefix("var ") {
            match parse_local_decl(rest, true, ll.line_no, ll.col) {
                Ok(st) => stmts.push(st),
                Err(msg) => ctx.hard_err("KORA003", ll.line_no, ll.col, msg, None),
            }
            *pos += 1;
        } else if t.starts_with("if ") {
            stmts.push(parse_if_stmt(lines, pos, block_indent, inside_interactive, ctx));
        } else if t.starts_with("for ") {
            stmts.push(parse_for_stmt(lines, pos, block_indent, inside_interactive, ctx));
        } else if t.starts_with("when ") {
            stmts.push(parse_when_stmt(lines, pos, block_indent, inside_interactive, ctx));
        } else if looks_like_widget_or_component(t) {
            if let Some(wn) = parse_widget_stmt(lines, pos, block_indent, inside_interactive, ctx) {
                stmts.push(Stmt::Widget(wn));
            }
        } else {
            stmts.push(Stmt::RawExpr {
                expr: t.to_string(),
                src_line: ll.line_no,
                src_col: ll.col,
            });
            *pos += 1;
        }
    }
    stmts
}

fn looks_like_widget_or_component(t: &str) -> bool {
    let first = t.chars().next().unwrap_or(' ');
    first.is_ascii_uppercase()
        && (t.contains('(') || t.ends_with(':') || is_valid_ident(t))
}

fn parse_state_decl(rest: &str, line_no: u64, col: u64) -> Result<StateDecl, String> {
    let Some((lhs, init_expr)) = split_top_level_eq(rest) else {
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
        ty: ty.to_string(),
        signal_ctor,
        init_expr: init.to_string(),
        src_line: line_no,
        src_col: col,
    })
}

fn parse_derived_decl(rest: &str, line_no: u64, col: u64) -> Result<DerivedDecl, String> {
    let Some((lhs, expr)) = split_top_level_eq(rest) else {
        return Err(format!("Derived declaration at line {} must use `derived name: Type = expr`", line_no));
    };
    let Some((name_raw, ty_raw)) = lhs.split_once(':') else {
        return Err(format!("Derived declaration at line {} is missing `: Type`", line_no));
    };
    let name = name_raw.trim();
    let ty = ty_raw.trim();
    let body = expr.trim();
    validate_ident(name, "derived name", line_no)?;
    if body.is_empty() {
        return Err(format!("Derived '{}' at line {} is missing expression", name, line_no));
    }
    let Some((computed_ctor, computer_iface)) = computed_for_type(ty) else {
        return Err(format!(
            "Unsupported derived type '{}' for '{}' at line {} (expected f32 or i32 for ComputedF32/ComputedI32)",
            ty, name, line_no
        ));
    };
    Ok(DerivedDecl {
        name: name.to_string(),
        ty: ty.to_string(),
        computed_ctor,
        computer_iface,
        expr: body.to_string(),
        src_line: line_no,
        src_col: col,
    })
}

fn parse_local_decl(rest: &str, is_var: bool, line_no: u64, col: u64) -> Result<Stmt, String> {
    let Some((lhs, expr)) = split_top_level_eq(rest) else {
        return Err(format!("Local binding at line {} is missing '='", line_no));
    };
    let (name_raw, ty_opt) = if let Some((n, t)) = lhs.split_once(':') {
        (n.trim(), Some(t.trim().to_string()))
    } else {
        (lhs.trim(), None)
    };
    validate_ident(name_raw, "variable name", line_no)?;
    Ok(Stmt::Local {
        name: name_raw.to_string(),
        ty: ty_opt,
        expr: expr.trim().to_string(),
        is_var,
        src_line: line_no,
        src_col: col,
    })
}

fn parse_if_stmt(
    lines: &[LogicalLine],
    pos: &mut usize,
    block_indent: usize,
    inside_interactive: bool,
    ctx: &mut ParseCtx<'_>,
) -> Stmt {
    let start_line = lines[*pos].line_no;
    let start_col = lines[*pos].col;
    let mut branches = Vec::new();
    let mut else_body = Vec::new();

    let first_cond = lines[*pos]
        .text
        .strip_prefix("if ")
        .and_then(|s| s.strip_suffix(':'))
        .map(str::trim)
        .unwrap_or("true")
        .to_string();
    *pos += 1;
    let first_body = if *pos < lines.len() && lines[*pos].indent > block_indent {
        parse_block(lines, pos, lines[*pos].indent, inside_interactive, ctx)
    } else {
        Vec::new()
    };
    branches.push((first_cond, first_body, start_line, start_col));

    while *pos < lines.len() && lines[*pos].indent == block_indent {
        let cur = &lines[*pos];
        if let Some(cond_raw) = cur.text.strip_prefix("elif ") {
            let cond = cond_raw.strip_suffix(':').unwrap_or(cond_raw).trim().to_string();
            let ln = cur.line_no;
            let col = cur.col;
            *pos += 1;
            let body = if *pos < lines.len() && lines[*pos].indent > block_indent {
                parse_block(lines, pos, lines[*pos].indent, inside_interactive, ctx)
            } else {
                Vec::new()
            };
            branches.push((cond, body, ln, col));
        } else if cur.text == "else:" {
            *pos += 1;
            if *pos < lines.len() && lines[*pos].indent > block_indent {
                else_body = parse_block(lines, pos, lines[*pos].indent, inside_interactive, ctx);
            }
            break;
        } else {
            break;
        }
    }

    Stmt::If {
        branches,
        else_body,
        src_line: start_line,
        src_col: start_col,
    }
}

fn parse_for_stmt(
    lines: &[LogicalLine],
    pos: &mut usize,
    block_indent: usize,
    inside_interactive: bool,
    ctx: &mut ParseCtx<'_>,
) -> Stmt {
    let ll = &lines[*pos];
    let ln = ll.line_no;
    let col = ll.col;
    let inner = ll
        .text
        .strip_prefix("for ")
        .and_then(|s| s.strip_suffix(':'))
        .unwrap_or("")
        .trim();
    let (var_name, iterable) = if let Some((v, it)) = inner.split_once(" in ") {
        (v.trim().to_string(), it.trim().to_string())
    } else {
        ctx.hard_err(
            "KORA003",
            ln,
            col,
            format!("Invalid `for` header at line {}: '{}'", ln, ll.text),
            Some("Use `for item in items:` or `for i in 0..count:`"),
        );
        ("i".to_string(), "0..0".to_string())
    };
    *pos += 1;
    let body = if *pos < lines.len() && lines[*pos].indent > block_indent {
        parse_block(lines, pos, lines[*pos].indent, inside_interactive, ctx)
    } else {
        Vec::new()
    };
    Stmt::For {
        var_name,
        iterable,
        body,
        src_line: ln,
        src_col: col,
    }
}

fn parse_when_stmt(
    lines: &[LogicalLine],
    pos: &mut usize,
    block_indent: usize,
    inside_interactive: bool,
    ctx: &mut ParseCtx<'_>,
) -> Stmt {
    let ll = &lines[*pos];
    let ln = ll.line_no;
    let col = ll.col;
    let subject = ll
        .text
        .strip_prefix("when ")
        .and_then(|s| s.strip_suffix(':'))
        .unwrap_or("")
        .trim()
        .to_string();
    *pos += 1;
    let mut arms = Vec::new();
    let mut else_body = Vec::new();

    if *pos < lines.len() && lines[*pos].indent > block_indent {
        let arm_indent = lines[*pos].indent;
        while *pos < lines.len() && lines[*pos].indent >= arm_indent {
            let arm_ll = &lines[*pos];
            if arm_ll.indent != arm_indent {
                *pos += 1;
                continue;
            }
            if let Some((pat_raw, rhs_raw)) = split_arrow(&arm_ll.text) {
                let pat = pat_raw.trim().to_string();
                let rhs = rhs_raw.trim();
                let aln = arm_ll.line_no;
                let acol = arm_ll.col;
                *pos += 1;
                let body = if rhs.is_empty() {
                    if *pos < lines.len() && lines[*pos].indent > arm_indent {
                        parse_block(lines, pos, lines[*pos].indent, inside_interactive, ctx)
                    } else {
                        Vec::new()
                    }
                } else if looks_like_widget_or_component(rhs) {
                    let fake = vec![LogicalLine {
                        indent: arm_indent + 4,
                        line_no: aln,
                        col: acol,
                        text: rhs.to_string(),
                        had_tab: false,
                    }];
                    let mut fp = 0usize;
                    parse_block(&fake, &mut fp, arm_indent + 4, inside_interactive, ctx)
                } else {
                    vec![Stmt::RawExpr {
                        expr: rhs.to_string(),
                        src_line: aln,
                        src_col: acol,
                    }]
                };
                if pat == "else" {
                    else_body = body;
                } else {
                    arms.push((pat, body, aln, acol));
                }
            } else {
                ctx.hard_err(
                    "KORA003",
                    arm_ll.line_no,
                    arm_ll.col,
                    format!("Invalid `when` branch at line {}: '{}'", arm_ll.line_no, arm_ll.text),
                    Some("Use `pattern -> Widget(...)` or `else -> Widget(...)`"),
                );
                *pos += 1;
            }
        }
    }

    Stmt::When {
        subject,
        arms,
        else_body,
        src_line: ln,
        src_col: col,
    }
}

fn parse_widget_stmt(
    lines: &[LogicalLine],
    pos: &mut usize,
    expected_indent: usize,
    inside_interactive: bool,
    ctx: &mut ParseCtx<'_>,
) -> Option<WidgetNode> {
    let ll = &lines[*pos];
    let line_no = ll.line_no;
    let col = ll.col;
    let text_line = ll.text.as_str();
    let has_colon = text_line.ends_with(':');
    let head = if has_colon {
        text_line[..text_line.len() - 1].trim()
    } else {
        text_line.trim()
    };

    let (kind, raw_args) = if let Some((k, args)) = split_call_head(head) {
        (k.to_string(), Some(args.to_string()))
    } else if head.contains('(') {
        ctx.hard_err(
            "KORA003",
            line_no,
            col,
            format!("Unclosed '(' on widget at line {}: '{}'", line_no, text_line),
            None,
        );
        *pos += 1;
        skip_deeper(lines, pos, expected_indent);
        return None;
    } else {
        (head.to_string(), None)
    };

    let builtin = lookup_widget(&kind);
    let is_custom = builtin.is_none() && ctx.known_custom.contains(&kind);
    if builtin.is_none() && !is_custom {
        let diag = check_unknown_widget_diag(ctx.path, line_no, col, &kind, &ctx.all_widget_names);
        ctx.diagnostics.push(diag);
        ctx.hard_errors
            .push(format!("Unsupported .kora widget '{}' at line {}", kind, line_no));
        *pos += 1;
        skip_deeper(lines, pos, expected_indent);
        return None;
    }

    let mut props: Vec<Prop> = Vec::new();
    let mut handlers: Vec<(String, EventHandler, u64)> = Vec::new();

    if let Some(args_str) = raw_args {
        match split_top_level_commas(&args_str, line_no) {
            Ok(items) => {
                for (idx, item) in items.into_iter().enumerate() {
                    let trimmed = item.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let arg_col = col.saturating_add(
                        text_line.find(trimmed).unwrap_or(0) as u64,
                    );
                    if let Some((k, v)) = split_two_way(trimmed) {
                        let key = k.trim();
                        let val = v.trim();
                        if let Some(def) = builtin {
                            if !def.allowed_props.contains(&key) {
                                check_unknown_prop(ctx.path, line_no, arg_col, def, key, &mut ctx.diagnostics);
                            } else {
                                check_prop_value_diags(
                                    ctx.path,
                                    line_no,
                                    arg_col,
                                    def,
                                    key,
                                    val,
                                    ctx.strict_tokens,
                                    ctx.strict_ripples,
                                    &mut ctx.diagnostics,
                                );
                            }
                        }
                        props.push(Prop {
                            key: key.to_string(),
                            val: val.to_string(),
                            two_way: true,
                            col: arg_col,
                        });
                    } else if let Some((k, v)) = split_top_level_eq(trimmed) {
                        let key = k.trim();
                        let val = v.trim();
                        if val.is_empty() {
                            ctx.hard_err(
                                "KORA003",
                                line_no,
                                arg_col,
                                format!("Empty value for property '{}' on '{}' at line {}", key, kind, line_no),
                                None,
                            );
                            continue;
                        }
                        if let Some(def) = builtin {
                            if !def.allowed_props.contains(&key) {
                                check_unknown_prop(ctx.path, line_no, arg_col, def, key, &mut ctx.diagnostics);
                            } else {
                                check_prop_value_diags(
                                    ctx.path,
                                    line_no,
                                    arg_col,
                                    def,
                                    key,
                                    val,
                                    ctx.strict_tokens,
                                    ctx.strict_ripples,
                                    &mut ctx.diagnostics,
                                );
                            }
                        }
                        if is_event_key(key) {
                            handlers.push((key.to_string(), EventHandler::Expr(val.to_string()), line_no));
                        }
                        props.push(Prop {
                            key: key.to_string(),
                            val: val.to_string(),
                            two_way: false,
                            col: arg_col,
                        });
                    } else if let Some((k, v)) = split_top_level_colon(trimmed)
                        && is_event_key(k.trim())
                    {
                        let key = k.trim();
                        let val = v.trim();
                        if val.is_empty() {
                            ctx.hard_err(
                                "KORA003",
                                line_no,
                                arg_col,
                                format!("Empty handler body for '{}' on '{}' at line {}", key, kind, line_no),
                                None,
                            );
                            continue;
                        }
                        handlers.push((key.to_string(), EventHandler::Expr(val.to_string()), line_no));
                        props.push(Prop {
                            key: key.to_string(),
                            val: val.to_string(),
                            two_way: false,
                            col: arg_col,
                        });
                    } else if idx == 0 {
                        if let Some(def) = builtin {
                            if let Some(pos_key) = def.positional_prop {
                                check_prop_value_diags(
                                    ctx.path,
                                    line_no,
                                    arg_col,
                                    def,
                                    pos_key,
                                    trimmed,
                                    ctx.strict_tokens,
                                    ctx.strict_ripples,
                                    &mut ctx.diagnostics,
                                );
                                props.push(Prop {
                                    key: pos_key.to_string(),
                                    val: trimmed.to_string(),
                                    two_way: false,
                                    col: arg_col,
                                });
                            } else {
                                ctx.hard_err(
                                    "KORA003",
                                    line_no,
                                    arg_col,
                                    format!("Widget '{}' does not accept a positional argument at line {}", kind, line_no),
                                    None,
                                );
                            }
                        } else {
                            // Custom component positional argument preserved in order via `__pos{idx}`.
                            props.push(Prop {
                                key: format!("__pos{}", idx),
                                val: trimmed.to_string(),
                                two_way: false,
                                col: arg_col,
                            });
                        }
                    } else if is_custom {
                        props.push(Prop {
                            key: format!("__pos{}", idx),
                            val: trimmed.to_string(),
                            two_way: false,
                            col: arg_col,
                        });
                    } else {
                        ctx.hard_err(
                            "KORA003",
                            line_no,
                            arg_col,
                            format!("Expected `key=value` argument on '{}' at line {}: '{}'", kind, line_no, trimmed),
                            None,
                        );
                    }
                }
            }
            Err(msg) => {
                ctx.hard_err("KORA003", line_no, col, msg, None);
            }
        }
    }

    let self_interactive = props.iter().any(|p| p.key == "onClick" || p.key == "onLongClick")
        || matches!(kind.as_str(), "Button" | "ToggleButton" | "IconButton" | "IconToggleButton" | "Chip");
    if inside_interactive && self_interactive && builtin.is_some_and(|d| d.supports_ripple_prop) {
        let disabled = props.iter().any(|p| p.key == "ripple" && p.val.trim() == "false");
        if !disabled {
            check_nested_ripple_diag(ctx.path, line_no, col, &kind, ctx.strict_ripples, &mut ctx.diagnostics);
        }
    }
    let child_interactive = inside_interactive
        || (props.iter().any(|p| p.key == "onClick")
            && builtin.is_some_and(|d| d.is_container && d.supports_ripple_prop)
            && !props.iter().any(|p| p.key == "ripple" && p.val.trim() == "false"));

    *pos += 1;
    let mut children = Vec::new();
    let mut slots = Vec::new();

    if has_colon {
        if *pos < lines.len() && lines[*pos].indent > expected_indent {
            let child_indent = lines[*pos].indent;
            let allows_children = is_custom || builtin.is_some_and(|d| d.is_container);
            while *pos < lines.len() && lines[*pos].indent >= child_indent {
                let cll = &lines[*pos];
                if cll.indent != child_indent {
                    ctx.hard_err(
                        "KORA003",
                        cll.line_no,
                        cll.col,
                        format!(
                            "Inconsistent child indentation at line {} (expected {} spaces, got {}): '{}'",
                            cll.line_no, child_indent, cll.indent, cll.text
                        ),
                        None,
                    );
                    *pos += 1;
                    continue;
                }

                // Event handler clause inside widget block (`onClick: expr` or `onClick:\n ...`).
                if let Some((ev_k, ev_rhs)) = split_top_level_colon(&cll.text) {
                    let ev_key = ev_k.trim();
                    if is_event_key(ev_key) {
                        let ev_line = cll.line_no;
                        let rhs = ev_rhs.trim();
                        *pos += 1;
                        if rhs.is_empty() {
                            let mut body_lines = Vec::new();
                            if *pos < lines.len() && lines[*pos].indent > child_indent {
                                let bi = lines[*pos].indent;
                                while *pos < lines.len() && lines[*pos].indent >= bi {
                                    body_lines.push(lines[*pos].text.clone());
                                    *pos += 1;
                                }
                            }
                            handlers.push((ev_key.to_string(), EventHandler::Block(body_lines), ev_line));
                        } else {
                            handlers.push((ev_key.to_string(), EventHandler::Expr(rhs.to_string()), ev_line));
                        }
                        continue;
                    }
                    if let Some(slot_name) = ev_key.strip_prefix("slot ").map(str::trim) {
                        let sln = cll.line_no;
                        *pos += 1;
                        let sbody = if *pos < lines.len() && lines[*pos].indent > child_indent {
                            parse_block(lines, pos, lines[*pos].indent, child_interactive, ctx)
                        } else {
                            Vec::new()
                        };
                        slots.push((slot_name.to_string(), sbody, sln));
                        continue;
                    }
                }

                if !allows_children {
                    ctx.hard_err(
                        "KORA003",
                        cll.line_no,
                        cll.col,
                        format!("Leaf widget '{}' cannot have child nodes (line {})", kind, cll.line_no),
                        Some("Remove nested children or wrap in `Column:` / `Row:` / `Box:`"),
                    );
                    *pos += 1;
                    skip_deeper(lines, pos, child_indent);
                    continue;
                }

                let mut parsed = parse_block(lines, pos, child_indent, child_interactive, ctx);
                children.append(&mut parsed);
            }
        }
    } else if *pos < lines.len() && lines[*pos].indent > expected_indent {
        ctx.hard_err(
            "KORA003",
            line_no,
            col,
            format!("Missing ':' after '{}' before nested children at line {}", kind, line_no),
            None,
        );
        skip_deeper(lines, pos, expected_indent);
    }

    Some(WidgetNode {
        kind,
        is_custom,
        props,
        handlers,
        children,
        slots,
        src_line: line_no,
        src_col: col,
    })
}

fn skip_deeper(lines: &[LogicalLine], pos: &mut usize, parent_indent: usize) {
    while *pos < lines.len() && lines[*pos].indent > parent_indent {
        *pos += 1;
    }
}
