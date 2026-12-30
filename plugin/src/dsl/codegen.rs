//! Retained-reactive GL-26 code emitter for `.kora` templates.
//!
//! Guarantees:
//! - Multi-root components wrap cleanly with `KoraLayout.column(__kora_ctx, ...)` + `pushParent` + `defer __kora_ctx.popParent()`.
//! - Every `pushParent` is paired with `defer __kora_ctx.popParent()` (scoped via `if true:` for sibling containers).
//! - All 10+ `bindSignal` widgets emit `Widget.bindSignal(__kora_ctx, id, sig)` WITHOUT duplicate `.subscribe(...)`.
//! - Reactive expressions on bindable widgets (e.g. `Text(f"Count: {count.get()}")`) emit `subscribeCallback`!
//! - `derived name: f32/i32 = expr` lowers to `ComputedF32`/`ComputedI32` with auto-`invalidate()` callbacks!
//! - Theme accessors (`theme.colors.*`, `colors.*`, `theme.motion.*`, `theme.type.*`) rewrite cleanly.
//! - Canonical nested `import:` block with zero duplicates or unused imports.
//! - Exact `source_map` line/column mappings on emitted lines.

use std::collections::BTreeSet;

use crate::dsl::ast::{ComponentDecl, EventHandler, KoraFile, Stmt, WidgetNode};
use crate::dsl::lexer::{bare_ident, bare_signal_get, references_ident};
use crate::dsl::registry::{lookup_widget, map_align, map_size};
use crate::symbols::{lookup_color_role, lookup_type_role};

#[derive(Clone, Debug)]
pub struct LineMap {
    pub gen_line: u64,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Default)]
struct ImportSet {
    core: BTreeSet<&'static str>,
    gfx: BTreeSet<String>,
    md3e: BTreeSet<&'static str>,
    layout: BTreeSet<&'static str>,
    tokens: bool,
    motion: bool,
    text: bool,
    adaptive: bool,
    extra_user: BTreeSet<String>,
}

struct Emitter {
    code: String,
    mappings: Vec<LineMap>,
    gen_line: u64,
    next_id: usize,
    minify: bool,
    state_names: Vec<String>,
    derived_names: Vec<String>,
}

impl Emitter {
    fn new(minify: bool) -> Self {
        Self {
            code: String::new(),
            mappings: Vec::new(),
            gen_line: 1,
            next_id: 0,
            minify,
            state_names: Vec::new(),
            derived_names: Vec::new(),
        }
    }

    fn tmp(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        if self.minify {
            format!("__k{id}")
        } else {
            format!("{prefix}{id}")
        }
    }

    fn emit_line(&mut self, indent: usize, line: &str, src_line: u64, src_col: u64) {
        if src_line > 0 {
            self.mappings.push(LineMap {
                gen_line: self.gen_line,
                src_line,
                src_col: src_col.max(1),
            });
        }
        for _ in 0..indent {
            self.code.push(' ');
        }
        self.code.push_str(line);
        self.code.push('\n');
        self.gen_line += 1;
    }

    fn emit_blank(&mut self) {
        if !self.minify {
            self.code.push('\n');
            self.gen_line += 1;
        }
    }
}

pub fn emit_kora_file(file: &KoraFile, minify: bool) -> (String, Vec<(u64, u64, u64)>) {
    let mut imps = ImportSet::default();
    imps.core.insert("KoraContext");
    imps.core.insert("NodePool");

    let mut has_multi_root = false;
    for comp in &file.components {
        let widget_roots = comp
            .body
            .iter()
            .filter(|s| matches!(s, Stmt::Widget(_) | Stmt::If { .. } | Stmt::For { .. } | Stmt::When { .. }))
            .count();
        if widget_roots > 1 {
            has_multi_root = true;
        }
        scan_stmts_imports(&comp.body, &mut imps);
    }
    if has_multi_root {
        imps.layout.insert("KoraLayout");
    }

    // Merge user imports cleanly into structured ImportSet (zero flat/nested duplication!).
    for (raw_imp, _) in &file.imports {
        merge_user_import(raw_imp, &mut imps);
    }

    let mut em = Emitter::new(minify);

    if let Some(pkg) = &file.package {
        em.emit_line(0, &format!("package {}", pkg.trim()), 1, 1);
        em.emit_blank();
    }

    emit_canonical_imports(&mut em, &imps);
    em.emit_blank();

    for (ci, comp) in file.components.iter().enumerate() {
        if ci > 0 {
            em.emit_blank();
        }
        emit_component(&mut em, comp);
    }

    let maps = em
        .mappings
        .into_iter()
        .map(|m| (m.gen_line, m.src_line, m.src_col))
        .collect();
    (em.code, maps)
}

fn merge_user_import(raw: &str, imps: &mut ImportSet) {
    let trimmed = raw.trim().strip_prefix("import ").unwrap_or(raw.trim()).trim();
    if let Some((pkg, items)) = trimmed.split_once(':') {
        let p = pkg.trim();
        for item in items.split(',') {
            let it = item.trim();
            if it.is_empty() {
                continue;
            }
            if p == "kora.gfx" {
                imps.gfx.insert(it.to_string());
            } else if p == "kora.core" {
                match it {
                    "KoraContext" => { imps.core.insert("KoraContext"); }
                    "NodePool" => { imps.core.insert("NodePool"); }
                    "SignalI32" => { imps.core.insert("SignalI32"); }
                    "SignalF32" => { imps.core.insert("SignalF32"); }
                    "SignalBool" => { imps.core.insert("SignalBool"); }
                    "SignalStr" => { imps.core.insert("SignalStr"); }
                    "SignalObj" => { imps.core.insert("SignalObj"); }
                    "ComputedF32" => { imps.core.insert("ComputedF32"); }
                    "ComputedI32" => { imps.core.insert("ComputedI32"); }
                    "FloatComputer" => { imps.core.insert("FloatComputer"); }
                    "IntComputer" => { imps.core.insert("IntComputer"); }
                    _ => { imps.extra_user.insert(format!("import {p}: {it}")); }
                }
            } else if p == "kora.md3e" {
                if let Some(def_name) = known_md3e_static(it) {
                    imps.md3e.insert(def_name);
                } else {
                    imps.extra_user.insert(format!("import {p}: {it}"));
                }
            } else if p == "kora.layout" && it == "KoraLayout" {
                imps.layout.insert("KoraLayout");
            } else {
                imps.extra_user.insert(format!("import {p}: {it}"));
            }
        }
    } else if !trimmed.is_empty() {
        imps.extra_user.insert(format!("import {trimmed}"));
    }
}

fn known_md3e_static(name: &str) -> Option<&'static str> {
    const KNOWN: &[&str] = &[
        "Md3eStyle", "Surface", "Text", "RichText", "Icon", "Divider", "Badge", "BadgedBox",
        "Scrim", "DragHandle", "VerticalDragHandle", "Button", "ToggleButton", "IconButton",
        "IconToggleButton", "ButtonGroup", "VerticalButtonGroup", "SplitButton", "Fab",
        "ExtendedFab", "FabMenu", "Checkbox", "RadioButton", "Switch", "Chip", "Slider",
        "CenteredSlider", "VerticalSlider", "RangeSlider", "SingleChoiceSegmentedButtonRow",
        "MultiChoiceSegmentedButtonRow", "TextField", "OutlinedTextField", "SecureTextField",
        "ScrollField", "LoadingIndicator", "ContainedLoadingIndicator", "LinearWavyProgress",
        "CircularWavyProgress", "LinearProgressIndicator", "CircularProgressIndicator", "Card",
        "ListItem", "SegmentedListItem", "Carousel", "PullToRefresh", "SwipeToDismissBox",
        "NavigationBar", "ShortNavigationBar", "FloatingNavigationBar", "NavigationRail",
        "WideNavigationRail", "TabRow", "FloatingToolbar", "DockedToolbar", "AppBar",
        "SearchBar", "ModalBottomSheet", "AlertDialog", "SnackbarHost", "KoraMenu",
        "ExposedDropdownMenu", "Tooltip", "DatePicker", "TimePicker", "InteractiveScrollbar",
        "Scaffold", "Label",
    ];
    KNOWN.iter().copied().find(|k| *k == name)
}

fn emit_canonical_imports(em: &mut Emitter, imps: &ImportSet) {
    let core_list: Vec<&str> = imps.core.iter().copied().collect();
    let gfx_list: Vec<&str> = imps.gfx.iter().map(String::as_str).collect();
    let layout_list: Vec<&str> = imps.layout.iter().copied().collect();
    let md3e_list: Vec<&str> = imps.md3e.iter().copied().collect();

    em.emit_line(0, "import:", 1, 1);
    em.emit_line(4, "kora:", 1, 1);
    em.emit_line(8, &format!("core: {}", core_list.join(", ")), 1, 1);
    if !gfx_list.is_empty() {
        em.emit_line(8, &format!("gfx: {}", gfx_list.join(", ")), 1, 1);
    }
    if !layout_list.is_empty() {
        if layout_list.len() == 1 {
            em.emit_line(8, &format!("layout.{}", layout_list[0]), 1, 1);
        } else {
            em.emit_line(8, &format!("layout: {}", layout_list.join(", ")), 1, 1);
        }
    }
    if !md3e_list.is_empty() {
        em.emit_line(8, &format!("md3e: {}", md3e_list.join(", ")), 1, 1);
    }
    if imps.tokens {
        em.emit_line(8, "tokens.ColorScheme", 1, 1);
    }
    if imps.motion {
        em.emit_line(8, "motion.MotionScheme", 1, 1);
    }
    if imps.text {
        em.emit_line(8, "text.RichTextBuilder", 1, 1);
    }
    if imps.adaptive {
        em.emit_line(8, "adaptive.WindowSizeClass", 1, 1);
    }
    for u in &imps.extra_user {
        em.emit_line(0, u, 1, 1);
    }
}

fn scan_stmts_imports(stmts: &[Stmt], imps: &mut ImportSet) {
    for s in stmts {
        match s {
            Stmt::State(st) => {
                imps.core.insert(st.signal_ctor);
                scan_expr_imports(&st.init_expr, imps);
            }
            Stmt::Derived(dv) => {
                imps.core.insert(dv.computed_ctor);
                imps.core.insert(dv.computer_iface);
                scan_expr_imports(&dv.expr, imps);
            }
            Stmt::Local { expr, .. } | Stmt::RawExpr { expr, .. } => scan_expr_imports(expr, imps),
            Stmt::If { branches, else_body, .. } => {
                for (cond, body, _, _) in branches {
                    scan_expr_imports(cond, imps);
                    scan_stmts_imports(body, imps);
                }
                scan_stmts_imports(else_body, imps);
            }
            Stmt::For { iterable, body, .. } => {
                scan_expr_imports(iterable, imps);
                scan_stmts_imports(body, imps);
            }
            Stmt::When { subject, arms, else_body, .. } => {
                scan_expr_imports(subject, imps);
                for (pat, body, _, _) in arms {
                    scan_expr_imports(pat, imps);
                    scan_stmts_imports(body, imps);
                }
                scan_stmts_imports(else_body, imps);
            }
            Stmt::Widget(w) => {
                if let Some(def) = lookup_widget(&w.kind) {
                    for m in def.md3e_imports {
                        imps.md3e.insert(m);
                    }
                    if def.uses_layout {
                        imps.layout.insert("KoraLayout");
                    }
                    if def.uses_animated {
                        imps.layout.insert(if w.kind == "NavTransitionHost" {
                            "NavTransitionHost"
                        } else {
                            "AnimatedVisibility"
                        });
                    }
                    if !def.uses_keyed.is_empty() {
                        imps.layout.insert(def.uses_keyed);
                    }
                }
                for p in &w.props {
                    scan_expr_imports(&p.val, imps);
                    if p.key == "weight" && w.kind != "Spacer" {
                        imps.layout.insert("KoraLayout");
                    }
                    if p.key == "style" {
                        imps.md3e.insert("Md3eStyle");
                    }
                    if matches!(p.key.as_str(), "role" | "bgRole" | "strokeRole" | "trackRole") {
                        imps.md3e.insert("Md3eStyle");
                    }
                }
                for (_, h, _) in &w.handlers {
                    match h {
                        EventHandler::Expr(e) => scan_expr_imports(e, imps),
                        EventHandler::Block(ls) => {
                            for l in ls {
                                scan_expr_imports(l, imps);
                            }
                        }
                    }
                }
                scan_stmts_imports(&w.children, imps);
                for (_, sb, _) in &w.slots {
                    scan_stmts_imports(sb, imps);
                }
            }
        }
    }
}

fn scan_expr_imports(expr: &str, imps: &mut ImportSet) {
    if expr.contains("Symbol.") {
        imps.gfx.insert("Symbol".to_string());
    }
    if expr.contains("RichTextBuilder") {
        imps.text = true;
    }
    if expr.contains("WindowSizeClass") {
        imps.adaptive = true;
    }
    if expr.contains("theme.motion.") || expr.contains("MotionScheme.") {
        imps.motion = true;
    }
    if expr.contains("ColorScheme.") {
        imps.tokens = true;
    }
    for tok in expr.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if tok.starts_with("SHAPE_") && tok.len() > 6 {
            imps.gfx.insert(tok.to_string());
        }
    }
}

fn emit_component(em: &mut Emitter, comp: &ComponentDecl) {
    em.state_names.clear();
    em.derived_names.clear();
    em.next_id = 0;

    let mut has_comp_attr = false;
    for attr in &comp.attrs {
        if attr.name == "kora_component" {
            has_comp_attr = true;
        }
        em.emit_line(0, &attr.raw, attr.src_line, attr.src_col);
    }
    if !has_comp_attr {
        em.emit_line(0, "@kora_component", comp.src_line, comp.src_col);
    }
    let sig = if comp.params.is_empty() {
        format!("fn {}() -> i32:", comp.name)
    } else {
        format!("fn {}({}) -> i32:", comp.name, comp.params)
    };
    em.emit_line(0, &sig, comp.src_line, comp.src_col);
    em.emit_line(4, "val __kora_ctx = KoraContext.active()", comp.src_line, comp.src_col);
    em.emit_line(4, "if __kora_ctx == null:", comp.src_line, comp.src_col);
    em.emit_line(8, "return -1", comp.src_line, comp.src_col);
    em.emit_line(4, "val __pool = __kora_ctx.pool", comp.src_line, comp.src_col);

    // Emit declarations (state / derived / val / var) before UI tree so callbacks capture them cleanly.
    let mut ui_stmts: Vec<&Stmt> = Vec::new();
    for s in &comp.body {
        match s {
            Stmt::State(st) => {
                let init_rw = rewrite_theme_expr(&st.init_expr);
                em.emit_line(
                    4,
                    &format!("val {} = {}({})", st.name, st.signal_ctor, init_rw),
                    st.src_line,
                    st.src_col,
                );
                em.emit_line(4, &format!("{}.bindContext(__kora_ctx)", st.name), st.src_line, st.src_col);
                em.state_names.push(st.name.clone());
            }
            Stmt::Derived(dv) => {
                let expr_rw = rewrite_theme_expr(&dv.expr);
                em.emit_line(
                    4,
                    &format!("val {} = {}(|| => {{ return {} }})", dv.name, dv.computed_ctor, expr_rw),
                    dv.src_line,
                    dv.src_col,
                );
                em.emit_line(4, &format!("{}.bindContext(__kora_ctx)", dv.name), dv.src_line, dv.src_col);
                let deps: Vec<String> = em
                    .state_names
                    .iter()
                    .filter(|sn| references_ident(&dv.expr, sn))
                    .cloned()
                    .collect();
                for dep in deps {
                    em.emit_line(
                        4,
                        &format!("{dep}.subscribeCallback(|| => {{ {}.invalidate() }})", dv.name),
                        dv.src_line,
                        dv.src_col,
                    );
                }
                em.derived_names.push(dv.name.clone());
            }
            Stmt::Local { name, ty, expr, is_var, src_line, src_col } => {
                let kw = if *is_var { "var" } else { "val" };
                let expr_rw = rewrite_theme_expr(expr);
                let line = match ty {
                    Some(t) => format!("{kw} {name}: {t} = {expr_rw}"),
                    None => format!("{kw} {name} = {expr_rw}"),
                };
                em.emit_line(4, &line, *src_line, *src_col);
            }
            other => ui_stmts.push(other),
        }
    }

    let root_var = if ui_stmts.len() == 1 {
        if let Stmt::Widget(w) = ui_stmts[0] {
            emit_widget(em, w, 4)
        } else {
            emit_multi_root(em, &ui_stmts, comp.src_line, comp.src_col)
        }
    } else if ui_stmts.is_empty() {
        let rv = em.tmp("__n");
        em.emit_line(
            4,
            &format!("val {rv} = KoraLayout.column(__kora_ctx, 0.0f, 0.0f, NodePool.AL_START, null)"),
            comp.src_line,
            comp.src_col,
        );
        rv
    } else {
        emit_multi_root(em, &ui_stmts, comp.src_line, comp.src_col)
    };

    em.emit_line(4, &format!("return {root_var}"), comp.src_line, comp.src_col);
}

fn emit_multi_root(em: &mut Emitter, stmts: &[&Stmt], src_line: u64, src_col: u64) -> String {
    let rv = em.tmp("__n");
    em.emit_line(
        4,
        &format!("val {rv} = KoraLayout.column(__kora_ctx, 0.0f, 0.0f, NodePool.AL_START, null)"),
        src_line,
        src_col,
    );
    em.emit_line(4, &format!("__kora_ctx.pushParent({rv})"), src_line, src_col);
    em.emit_line(4, "defer __kora_ctx.popParent()", src_line, src_col);
    for s in stmts {
        emit_stmt(em, s, 4);
    }
    rv
}

fn emit_stmt(em: &mut Emitter, stmt: &Stmt, indent: usize) {
    match stmt {
        Stmt::State(st) => {
            let init_rw = rewrite_theme_expr(&st.init_expr);
            em.emit_line(indent, &format!("val {} = {}({})", st.name, st.signal_ctor, init_rw), st.src_line, st.src_col);
            em.emit_line(indent, &format!("{}.bindContext(__kora_ctx)", st.name), st.src_line, st.src_col);
            em.state_names.push(st.name.clone());
        }
        Stmt::Derived(dv) => {
            let expr_rw = rewrite_theme_expr(&dv.expr);
            em.emit_line(
                indent,
                &format!("val {} = {}(|| => {{ return {} }})", dv.name, dv.computed_ctor, expr_rw),
                dv.src_line,
                dv.src_col,
            );
            em.emit_line(indent, &format!("{}.bindContext(__kora_ctx)", dv.name), dv.src_line, dv.src_col);
            em.derived_names.push(dv.name.clone());
        }
        Stmt::Local { name, ty, expr, is_var, src_line, src_col } => {
            let kw = if *is_var { "var" } else { "val" };
            let expr_rw = rewrite_theme_expr(expr);
            let line = match ty {
                Some(t) => format!("{kw} {name}: {t} = {expr_rw}"),
                None => format!("{kw} {name} = {expr_rw}"),
            };
            em.emit_line(indent, &line, *src_line, *src_col);
        }
        Stmt::If { branches, else_body, .. } => {
            for (idx, (cond, body, ln, col)) in branches.iter().enumerate() {
                let kw = if idx == 0 { "if" } else { "elif" };
                let cond_rw = rewrite_theme_expr(cond);
                em.emit_line(indent, &format!("{kw} {cond_rw}:"), *ln, *col);
                if body.is_empty() {
                    em.emit_line(indent + 4, "pass", *ln, *col);
                } else {
                    for b in body {
                        emit_stmt(em, b, indent + 4);
                    }
                }
            }
            if !else_body.is_empty() {
                em.emit_line(indent, "else:", 0, 1);
                for b in else_body {
                    emit_stmt(em, b, indent + 4);
                }
            }
        }
        Stmt::For { var_name, iterable, body, src_line, src_col } => {
            let it_rw = rewrite_theme_expr(iterable);
            em.emit_line(indent, &format!("for {var_name} in {it_rw}:"), *src_line, *src_col);
            if body.is_empty() {
                em.emit_line(indent + 4, "pass", *src_line, *src_col);
            } else {
                for b in body {
                    emit_stmt(em, b, indent + 4);
                }
            }
        }
        Stmt::When { subject, arms, else_body, src_line, src_col } => {
            let subj_rw = rewrite_theme_expr(subject);
            em.emit_line(indent, &format!("when {subj_rw}:"), *src_line, *src_col);
            for (pat, body, aln, acol) in arms {
                em.emit_line(indent + 4, &format!("{pat} ->"), *aln, *acol);
                if body.is_empty() {
                    em.emit_line(indent + 8, "pass", *aln, *acol);
                } else {
                    for b in body {
                        emit_stmt(em, b, indent + 8);
                    }
                }
            }
            if !else_body.is_empty() {
                em.emit_line(indent + 4, "else ->", *src_line, *src_col);
                for b in else_body {
                    emit_stmt(em, b, indent + 8);
                }
            }
        }
        Stmt::Widget(w) => {
            emit_widget(em, w, indent);
        }
        Stmt::RawExpr { expr, src_line, src_col } => {
            let rw = rewrite_theme_expr(expr);
            em.emit_line(indent, &rw, *src_line, *src_col);
        }
    }
}

fn emit_widget(em: &mut Emitter, node: &WidgetNode, indent: usize) -> String {
    let var = em.tmp("__n");
    let get = |k: &str| node.props.iter().find(|p| p.key == k).map(|p| p.val.as_str());
    let get_prop = |k: &str| node.props.iter().find(|p| p.key == k);
    // Unwraps a two-way bound signal (`prop <=> sig`) into `sig.get()` for constructor initial values.
    let get_val = |k: &str| -> Option<String> {
        let p = node.props.iter().find(|p| p.key == k)?;
        if p.two_way && let Some(id) = bare_ident(&p.val) {
            Some(format!("{id}.get()"))
        } else {
            Some(rewrite_theme_expr(&p.val))
        }
    };
    let get_handler = |k: &str| -> Option<String> {
        node.handlers
            .iter()
            .find(|(hk, _, _)| hk == k)
            .map(|(_, h, _)| format_handler(h))
    };

    // Custom component call (`MyCard(title="Hi")`).
    if node.is_custom {
        let mut args = Vec::new();
        for p in &node.props {
            let v = rewrite_theme_expr(&p.val);
            if p.key.starts_with("__pos") {
                args.push(v);
            } else {
                args.push(format!("{} = {}", p.key, v));
            }
        }
        em.emit_line(
            indent,
            &format!("val {var} = {}({})", node.kind, args.join(", ")),
            node.src_line,
            node.src_col,
        );
        if !node.children.is_empty() || !node.slots.is_empty() {
            em.emit_line(indent, &format!("__kora_ctx.pushParent({var})"), node.src_line, node.src_col);
            em.emit_line(indent, "if true:", node.src_line, node.src_col);
            em.emit_line(indent + 4, "defer __kora_ctx.popParent()", node.src_line, node.src_col);
            for ch in &node.children {
                emit_stmt(em, ch, indent + 4);
            }
            for (_, sb, _) in &node.slots {
                for ch in sb {
                    emit_stmt(em, ch, indent + 4);
                }
            }
        }
        return var;
    }

    let def = lookup_widget(&node.kind).expect("verified builtin widget");

    let tonal = get("tonal").is_some_and(|v| v == "true");
    let elevated = get("elevated").is_some_and(|v| v == "true");
    let filled = get("filled").is_some_and(|v| v == "true");
    let enabled = get("enabled").unwrap_or("true");
    let corner = get("corner").or_else(|| get("radius")).map(ensure_f32_literal);
    let elev = get("elevation").map(ensure_f32_literal);
    let pad = get("padding").map(ensure_f32_literal);
    let spacing = get("spacing").or_else(|| get("gap")).map(ensure_f32_literal);
    let clk = get_handler("onClick").or_else(|| get("onClick").map(rewrite_theme_expr)).unwrap_or_else(|| "null".to_string());
    let on_toggle = get_handler("onToggle").or_else(|| get_handler("onClick")).unwrap_or_else(|| "null".to_string());
    let on_change = get_handler("onChange").unwrap_or_else(|| "null".to_string());
    let on_select = get_handler("onSelect").unwrap_or_else(|| "null".to_string());

    let mut h_pad = false;
    let mut h_gap = false;
    let mut h_corner = false;
    let mut h_elev = false;
    let mut h_click = false;
    let mut h_size = false;
    let mut h_bg = false;
    let mut h_border = false;
    let mut need_children_scope = false;
    let mut bound_signal_name: Option<String> = None;

    match node.kind.as_str() {
        "Surface" => {
            let role = get("bgRole").or_else(|| get("role")).map(map_color_role).unwrap_or(if tonal { "Md3eStyle.ROLE_SURFACE_CONTAINER" } else { "Md3eStyle.ROLE_SURFACE" });
            let cr = corner.clone().unwrap_or_else(|| "22.0f".to_string());
            let el = elev.clone().unwrap_or_else(|| if elevated { "2.0f".to_string() } else { "0.0f".to_string() });
            let sw = get("strokeWidth").or_else(|| get("border")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let sr = get("strokeRole").map(map_color_role).unwrap_or("Md3eStyle.ROLE_OUTLINE_VARIANT");
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            let ov = get("bg").or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = Surface.create(__kora_ctx, {role}, {cr}, {el}, {sw}, {sr}, {pd}, {ov}, {clk}, null)"),
                node.src_line,
                node.src_col,
            );
            h_corner = true; h_elev = true; h_pad = true; h_click = true; h_bg = true; h_border = true;
            need_children_scope = !node.children.is_empty();
        }
        "Card" => {
            let variant = match get("variant") {
                Some("elevated") => "Card.VARIANT_ELEVATED",
                Some("outlined") => "Card.VARIANT_OUTLINED",
                Some("filled") => "Card.VARIANT_FILLED",
                _ => if elevated { "Card.VARIANT_ELEVATED" } else { "Card.VARIANT_FILLED" },
            };
            let pd = pad.clone().unwrap_or_else(|| "16.0f".to_string());
            let cr = corner.clone().unwrap_or_else(|| "24.0f".to_string());
            let morph = get("morphOnPress").unwrap_or("false");
            let w_raw = get("width").map(format_dp_or_sentinel).unwrap_or_else(|| "-2.0f".to_string());
            let h_raw = get("height").map(format_dp_or_sentinel).unwrap_or_else(|| "-1.0f".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = Card.create(__kora_ctx, {variant}, {pd}, {cr}, {clk}, {morph}, {w_raw}, {h_raw}, null)"),
                node.src_line,
                node.src_col,
            );
            h_corner = true; h_pad = true; h_click = true; h_size = true;
            need_children_scope = !node.children.is_empty();
        }
        "Column" => {
            let sp = spacing.clone().unwrap_or_else(|| "0.0f".to_string());
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            // KoraLayout.column stores its `align` parameter in `crossAlign`!
            let raw_align = get("align");
            let is_main_only = matches!(raw_align, Some("spaceBetween" | "spaceAround" | "spaceEvenly"));
            let cross_al = get("crossAlign")
                .or_else(|| if is_main_only { None } else { raw_align })
                .and_then(map_align)
                .unwrap_or("NodePool.AL_START");
            em.emit_line(
                indent,
                &format!("val {var} = KoraLayout.column(__kora_ctx, {sp}, {pd}, {cross_al}, null)"),
                node.src_line,
                node.src_col,
            );
            if let Some(ma) = get("mainAlign").or_else(|| if is_main_only { raw_align } else { None }).and_then(map_align) {
                em.emit_line(indent, &format!("__pool.mainAlign[{var}] = {ma}"), node.src_line, node.src_col);
            }
            h_gap = true; h_pad = true;
            need_children_scope = !node.children.is_empty();
        }
        "Row" => {
            let sp = spacing.clone().unwrap_or_else(|| "0.0f".to_string());
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            let main_al = get("mainAlign").or_else(|| get("align")).and_then(map_align).unwrap_or("NodePool.AL_START");
            let cross_al = get("crossAlign").and_then(map_align).unwrap_or("NodePool.AL_CENTER");
            em.emit_line(
                indent,
                &format!("val {var} = KoraLayout.row(__kora_ctx, {sp}, {pd}, {main_al}, {cross_al}, null)"),
                node.src_line,
                node.src_col,
            );
            h_gap = true; h_pad = true;
            need_children_scope = !node.children.is_empty();
        }
        "Box" => {
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            let w = format_dp_or_sentinel(get("width").unwrap_or("-1.0f"));
            let h = format_dp_or_sentinel(get("height").unwrap_or("-1.0f"));
            em.emit_line(
                indent,
                &format!("val {var} = KoraLayout.box(__kora_ctx, {pd}, {w}, {h}, null)"),
                node.src_line,
                node.src_col,
            );
            h_pad = true; h_size = true;
            need_children_scope = !node.children.is_empty();
        }
        "Flow" => {
            let hg = get("hGap").or_else(|| get("spacing")).or_else(|| get("gap")).map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let vg = get("vGap").or_else(|| get("spacing")).or_else(|| get("gap")).map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = KoraLayout.flow(__kora_ctx, {hg}, {vg}, {pd}, null)"),
                node.src_line,
                node.src_col,
            );
            h_gap = true; h_pad = true;
            need_children_scope = !node.children.is_empty();
        }
        "VScroll" | "HScroll" => {
            let m = if node.kind == "VScroll" { "vScroll" } else { "hScroll" };
            em.emit_line(indent, &format!("val {var} = KoraLayout.{m}(__kora_ctx, null)"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "Overlay" => {
            em.emit_line(indent, &format!("val {var} = KoraLayout.overlay(__kora_ctx, null)"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "AnimatedVisibility" => {
            let vis = get("visible").map(rewrite_theme_expr).unwrap_or_else(|| "true".to_string());
            let mode = match get("mode").or_else(|| get("transition")).or_else(|| get("animation")) {
                Some("slideVert") => "AnimatedVisibility.MODE_SLIDE_VERT",
                Some("slideHoriz") => "AnimatedVisibility.MODE_SLIDE_HORIZ",
                _ => "AnimatedVisibility.MODE_FADE_SCALE",
            };
            em.emit_line(
                indent,
                &format!("val {var} = AnimatedVisibility.create(__kora_ctx, {vis}, {mode}, null)"),
                node.src_line,
                node.src_col,
            );
            need_children_scope = !node.children.is_empty();
        }
        "NavTransitionHost" => {
            em.emit_line(indent, &format!("val {var} = NavTransitionHost.create(__kora_ctx, null)"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "KeyedList" => {
            let adapter = get("adapter").map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            let gap = spacing.clone().unwrap_or_else(|| "0.0f".to_string());
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            em.emit_line(indent, &format!("val {var} = KeyedList.create(__kora_ctx, {adapter}, {gap}, {pd})"), node.src_line, node.src_col);
            h_gap = true; h_pad = true;
        }
        "KeyedGrid" => {
            let adapter = get("adapter").map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            let cols = get("columns").unwrap_or("2");
            let hg = get("hGap").or_else(|| get("gap")).map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let vg = get("vGap").or_else(|| get("gap")).map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let pd = pad.clone().unwrap_or_else(|| "0.0f".to_string());
            em.emit_line(indent, &format!("val {var} = KeyedGrid.create(__kora_ctx, {adapter}, {cols}, {hg}, {vg}, {pd}, null)"), node.src_line, node.src_col);
            h_gap = true; h_pad = true;
        }
        "Pager" => {
            let adapter = get("adapter").map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            let horiz = get("horizontal").unwrap_or("true");
            let loop_v = get("looping").unwrap_or("false");
            let snap = get("snap").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = KoraPager.create(__kora_ctx, {adapter}, {horiz}, {loop_v}, {snap})"), node.src_line, node.src_col);
        }
        "Text" => {
            let txt = get_val("text").or_else(|| get_val("label")).unwrap_or_else(|| "\"\"".to_string());
            let type_role = map_type_role(get("style").unwrap_or("bodyMedium"));
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE");
            let max_lines = get("maxLines").unwrap_or("0");
            let al = get("align").and_then(map_align).unwrap_or("NodePool.AL_START");
            let ov = get("fg").or_else(|| get("textColor")).or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = Text.create(__kora_ctx, {txt}, {type_role}, {color_role}, {max_lines}, {al}, {ov})"),
                node.src_line,
                node.src_col,
            );
        }
        "RichText" => {
            let type_role = map_type_role(get("style").unwrap_or("bodyMedium"));
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE");
            let max_lines = get("maxLines").unwrap_or("0");
            let ls = get("lineSpacing").map(ensure_f32_literal).unwrap_or_else(|| "1.1f".to_string());
            let ov = get("fg").or_else(|| get("textColor")).or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            if let Some(sp) = get("spanned") {
                em.emit_line(indent, &format!("val {var} = RichText.createSpanned(__kora_ctx, {sp}, {type_role}, {color_role}, {max_lines}, {ls}, {ov})"), node.src_line, node.src_col);
            } else {
                let b = get("builder").map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
                em.emit_line(indent, &format!("val {var} = RichText.create(__kora_ctx, {b}, {type_role}, {color_role}, {max_lines}, {ls}, {ov})"), node.src_line, node.src_col);
            }
        }
        "Icon" => {
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.CIRCLE");
            let sz = get("size").or_else(|| get("width")).or_else(|| get("height")).map(ensure_f32_literal).unwrap_or_else(|| "24.0f".to_string());
            let color_role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE_VARIANT");
            let ov = get("fg").or_else(|| get("textColor")).or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            let a11y = get("a11yLabel").unwrap_or("null");
            em.emit_line(
                indent,
                &format!("val {var} = Icon.create(__kora_ctx, {sym}, {sz}, {}, {color_role}, {ov}, {a11y})", if filled { "true" } else { "false" }),
                node.src_line,
                node.src_col,
            );
            h_size = true;
        }
        "Button" => {
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let variant = match get("variant") {
                Some("tonal") => "Button.VARIANT_TONAL",
                Some("elevated") => "Button.VARIANT_ELEVATED",
                Some("outlined") => "Button.VARIANT_OUTLINED",
                Some("text") => "Button.VARIANT_TEXT",
                Some("filled") => "Button.VARIANT_FILLED",
                _ => if tonal { "Button.VARIANT_TONAL" } else { "Button.VARIANT_FILLED" },
            };
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let tsym = get("trailingSymbol").unwrap_or("-1");
            let shape_mode = match get("shape") {
                Some("square") => "Button.SHAPE_SQUARE",
                _ => "Button.SHAPE_ROUND",
            };
            em.emit_line(
                indent,
                &format!("val {var} = Button.create(__kora_ctx, {lbl}, {variant}, {sz}, {sym}, {tsym}, {shape_mode}, {enabled}, {clk})"),
                node.src_line,
                node.src_col,
            );
            h_click = true;
        }
        "ToggleButton" => {
            let lbl = get_val("label").or_else(|| get_val("text")).unwrap_or_else(|| "\"\"".to_string());
            let chk = get_val("checked").unwrap_or_else(|| "false".to_string());
            let variant = match get("variant") {
                Some("filled") => "Button.VARIANT_FILLED",
                Some("elevated") => "Button.VARIANT_ELEVATED",
                Some("outlined") => "Button.VARIANT_OUTLINED",
                Some("text") => "Button.VARIANT_TEXT",
                _ => "Button.VARIANT_TONAL",
            };
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let csym = get("checkedSymbol").unwrap_or("-1");
            let shape_mode = match get("shape") {
                Some("square") => "Button.SHAPE_SQUARE",
                _ => "Button.SHAPE_ROUND",
            };
            em.emit_line(
                indent,
                &format!("val {var} = ToggleButton.create(__kora_ctx, {lbl}, {chk}, {variant}, {sz}, {sym}, {csym}, {shape_mode}, {enabled}, {on_toggle})"),
                node.src_line,
                node.src_col,
            );
            h_click = true;
        }
        "IconButton" => {
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.CIRCLE");
            let variant = match get("variant") {
                Some("filled") => "IconButton.VARIANT_FILLED",
                Some("tonal") => "IconButton.VARIANT_TONAL",
                Some("outlined") => "IconButton.VARIANT_OUTLINED",
                _ => "IconButton.VARIANT_STANDARD",
            };
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let a11y = get("a11yLabel").unwrap_or("null");
            em.emit_line(
                indent,
                &format!("val {var} = IconButton.create(__kora_ctx, {sym}, {variant}, {sz}, IconButton.WIDTH_DEFAULT, {}, {enabled}, {a11y}, {clk})", if filled { "true" } else { "false" }),
                node.src_line,
                node.src_col,
            );
            h_click = true;
        }
        "IconToggleButton" => {
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.CIRCLE");
            let chk = get("checked").map(rewrite_theme_expr).unwrap_or_else(|| "false".to_string());
            let csym = get("checkedSymbol").unwrap_or("-1");
            let variant = match get("variant") {
                Some("filled") => "IconButton.VARIANT_FILLED",
                Some("outlined") => "IconButton.VARIANT_OUTLINED",
                Some("standard") => "IconButton.VARIANT_STANDARD",
                _ => "IconButton.VARIANT_TONAL",
            };
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let a11y = get("a11yLabel").unwrap_or("null");
            em.emit_line(
                indent,
                &format!("val {var} = IconToggleButton.create(__kora_ctx, {sym}, {chk}, {csym}, {variant}, {sz}, IconButton.WIDTH_DEFAULT, {enabled}, {a11y}, {on_toggle})"),
                node.src_line,
                node.src_col,
            );
            h_click = true;
        }
        "ButtonGroup" | "VerticalButtonGroup" => {
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let m = if get("variant") == Some("connected") { "connected" } else { "standard" };
            let ss = get("singleSelect").unwrap_or(if m == "connected" { "true" } else { "false" });
            let gap = spacing.clone().unwrap_or_else(|| "8.0f".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = {}::{m}(__kora_ctx, {sz}, {gap}, {ss}, null)", node.kind).replace("::", "."),
                node.src_line,
                node.src_col,
            );
            h_gap = true;
            need_children_scope = !node.children.is_empty();
        }
        "SplitButton" => {
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let variant = match get("variant") {
                Some("tonal") => "Button.VARIANT_TONAL",
                Some("outlined") => "Button.VARIANT_OUTLINED",
                _ => "Button.VARIANT_FILLED",
            };
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let exp = get("expanded").unwrap_or("false");
            let ol = get_handler("onLeadingClick").unwrap_or_else(|| clk.clone());
            let ot = get_handler("onTrailingClick").unwrap_or_else(|| "null".to_string());
            em.emit_line(
                indent,
                &format!("val {var} = SplitButton.create(__kora_ctx, {lbl}, {variant}, {sz}, {sym}, {exp}, {ol}, {ot}, {enabled})"),
                node.src_line,
                node.src_col,
            );
            h_click = true;
        }
        "Fab" => {
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.ADD");
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_M");
            let bg = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY_CONTAINER");
            let fg = get("role").map(paired_on_role).unwrap_or("Md3eStyle.ROLE_ON_PRIMARY_CONTAINER");
            let a11y = get("a11yLabel").unwrap_or("null");
            em.emit_line(indent, &format!("val {var} = Fab.create(__kora_ctx, {sym}, {sz}, {bg}, {fg}, {a11y}, {clk})"), node.src_line, node.src_col);
            h_click = true;
        }
        "ExtendedFab" => {
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.ADD");
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let sz = get("size").and_then(map_size).unwrap_or("Md3eStyle.SIZE_S");
            let bg = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY_CONTAINER");
            let fg = get("role").map(paired_on_role).unwrap_or("Md3eStyle.ROLE_ON_PRIMARY_CONTAINER");
            em.emit_line(indent, &format!("val {var} = ExtendedFab.create(__kora_ctx, {sym}, {lbl}, {sz}, {bg}, {fg}, {clk})"), node.src_line, node.src_col);
            h_click = true;
        }
        "FabMenu" => {
            let exp = get("expanded").unwrap_or("false");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.ADD");
            em.emit_line(indent, &format!("val {var} = FabMenu.create(__kora_ctx, {exp}, {sym}, null)"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "Checkbox" => {
            let chk_expr = get_val("checked").or_else(|| get_val("state")).unwrap_or_else(|| "false".to_string());
            let st_expr = if get("state").is_some() {
                chk_expr.clone()
            } else {
                format!("({chk_expr} ? Checkbox.STATE_ON : Checkbox.STATE_OFF)")
            };
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = Checkbox.create(__kora_ctx, {st_expr}, {lbl}, {enabled}, {on_toggle})"), node.src_line, node.src_col);
            h_click = true;
        }
        "RadioButton" => {
            let sel = get("selected").or_else(|| get("checked")).map(rewrite_theme_expr).unwrap_or_else(|| "false".to_string());
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            let os = get_handler("onSelect").unwrap_or_else(|| clk.clone());
            em.emit_line(indent, &format!("val {var} = RadioButton.create(__kora_ctx, {sel}, {lbl}, {enabled}, {os})"), node.src_line, node.src_col);
            h_click = true;
        }
        "Switch" => {
            let chk = get_val("checked").unwrap_or_else(|| "false".to_string());
            let wi = get("withIcons").unwrap_or("true");
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = Switch.create(__kora_ctx, {chk}, {wi}, {lbl}, {enabled}, {on_toggle})"), node.src_line, node.src_col);
            h_click = true;
        }
        "Chip" => {
            let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let sel = get("selected").unwrap_or(if filled { "true" } else { "false" });
            let tonal_flag = if get("tonal").is_some() { get("tonal").unwrap() } else { "true" };
            let on_close = get_handler("onClose").unwrap_or_else(|| "null".to_string());
            let line = match get("variant") {
                Some("assist") => format!("val {var} = Chip.assist(__kora_ctx, {lbl}, {sym}, {clk}, {tonal_flag})"),
                Some("input") => format!("val {var} = Chip.input(__kora_ctx, {lbl}, {sel}, {sym}, {on_close}, {on_toggle}, {tonal_flag})"),
                Some("suggestion") => format!("val {var} = Chip.suggestion(__kora_ctx, {lbl}, {sym}, {clk}, {tonal_flag})"),
                Some("people") => {
                    let init_txt = get("initials").unwrap_or("\"\"");
                    format!("val {var} = Chip.people(__kora_ctx, {lbl}, {init_txt}, {sel}, {on_close}, {tonal_flag}, {on_toggle})")
                }
                Some("elevatedAssist") => format!("val {var} = Chip.elevatedAssist(__kora_ctx, {lbl}, {sym}, {clk})"),
                Some("elevatedFilter") => format!("val {var} = Chip.elevatedFilter(__kora_ctx, {lbl}, {sel}, {sym}, {on_toggle})"),
                Some("elevatedSuggestion") => format!("val {var} = Chip.elevatedSuggestion(__kora_ctx, {lbl}, {sym}, {clk})"),
                Some("tonalFilter") => format!("val {var} = Chip.tonalFilter(__kora_ctx, {lbl}, {sel}, {sym}, {on_toggle})"),
                Some("tonalInput") => format!("val {var} = Chip.tonalInput(__kora_ctx, {lbl}, {sel}, {sym}, {on_close}, {on_toggle})"),
                _ => format!("val {var} = Chip.filter(__kora_ctx, {lbl}, {sel}, {sym}, {on_toggle}, {tonal_flag})"),
            };
            em.emit_line(indent, &line, node.src_line, node.src_col);
            h_click = true;
        }
        "Slider" => {
            let val_e = get_val("value").map(|s| ensure_f32_literal(&s)).unwrap_or_else(|| "0.5f".to_string());
            let min_e = get("min").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let max_e = get("max").map(ensure_f32_literal).unwrap_or_else(|| "1.0f".to_string());
            let steps = get("steps").unwrap_or("0");
            let bubble = get("showBubble").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = Slider.create(__kora_ctx, {val_e}, {min_e}, {max_e}, {steps}, {bubble}, {enabled}, {on_change})"), node.src_line, node.src_col);
        }
        "CenteredSlider" => {
            let val_e = get_val("value").map(|s| ensure_f32_literal(&s)).unwrap_or_else(|| "0.0f".to_string());
            let min_e = get("min").map(ensure_f32_literal).unwrap_or_else(|| "-1.0f".to_string());
            let max_e = get("max").map(ensure_f32_literal).unwrap_or_else(|| "1.0f".to_string());
            let cf = get("centerFraction").map(ensure_f32_literal).unwrap_or_else(|| "0.5f".to_string());
            let steps = get("steps").unwrap_or("0");
            let bubble = get("showBubble").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = CenteredSlider.create(__kora_ctx, {val_e}, {min_e}, {max_e}, {cf}, {steps}, {bubble}, {enabled}, {on_change})"), node.src_line, node.src_col);
        }
        "VerticalSlider" => {
            let val_e = get_val("value").map(|s| ensure_f32_literal(&s)).unwrap_or_else(|| "0.5f".to_string());
            let min_e = get("min").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let max_e = get("max").map(ensure_f32_literal).unwrap_or_else(|| "1.0f".to_string());
            let steps = get("steps").unwrap_or("0");
            let bubble = get("showBubble").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = VerticalSlider.create(__kora_ctx, {val_e}, {min_e}, {max_e}, {steps}, {bubble}, {enabled}, {on_change})"), node.src_line, node.src_col);
        }
        "RangeSlider" => {
            let st = get("start").map(ensure_f32_literal).unwrap_or_else(|| "0.25f".to_string());
            let en = get("end").map(ensure_f32_literal).unwrap_or_else(|| "0.75f".to_string());
            let min_e = get("min").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let max_e = get("max").map(ensure_f32_literal).unwrap_or_else(|| "1.0f".to_string());
            let bubble = get("showBubble").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = RangeSlider.create(__kora_ctx, {st}, {en}, {min_e}, {max_e}, {bubble}, {on_change}, {enabled})"), node.src_line, node.src_col);
        }
        "SingleChoiceSegmentedButtonRow" => {
            let labels = get("labels").or_else(|| get("items")).unwrap_or("null");
            let sel = get_val("selected").unwrap_or_else(|| "0".to_string());
            let icons = get("icons").unwrap_or("null");
            em.emit_line(indent, &format!("val {var} = SingleChoiceSegmentedButtonRow.create(__kora_ctx, {labels}, {sel}, {icons}, {on_select})"), node.src_line, node.src_col);
        }
        "MultiChoiceSegmentedButtonRow" => {
            let labels = get("labels").or_else(|| get("items")).unwrap_or("null");
            let chk = get("checked").unwrap_or("null");
            let icons = get("icons").unwrap_or("null");
            em.emit_line(indent, &format!("val {var} = MultiChoiceSegmentedButtonRow.create(__kora_ctx, {labels}, {chk}, {icons}, {on_toggle})"), node.src_line, node.src_col);
        }
        "TextField" | "OutlinedTextField" | "SecureTextField" => {
            let w_raw = get("width").map(format_dp_or_sentinel).unwrap_or_else(|| "-2.0f".to_string());
            if let Some(st) = get("state") {
                if node.kind == "TextField" && tonal {
                    let cr = corner.clone().unwrap_or_else(|| "24.0f".to_string());
                    em.emit_line(indent, &format!("val {var} = TextField.tonal(__kora_ctx, {st}, {w_raw}, {cr})"), node.src_line, node.src_col);
                } else if node.kind == "SecureTextField" {
                    let outl = get("outlined").unwrap_or("false");
                    em.emit_line(indent, &format!("val {var} = SecureTextField.create(__kora_ctx, {st}, {outl}, {w_raw})"), node.src_line, node.src_col);
                } else {
                    em.emit_line(indent, &format!("val {var} = {}.create(__kora_ctx, {st}, {w_raw})", node.kind), node.src_line, node.src_col);
                }
            } else {
                let sig = get("value").or_else(|| get("text")).unwrap_or("null");
                let lbl = get("label").unwrap_or("\"\"");
                let ph = get("placeholder").unwrap_or("\"\"");
                let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
                let sup = get("supporting").unwrap_or("\"\"");
                if node.kind == "SecureTextField" {
                    let outl = get("outlined").unwrap_or("false");
                    em.emit_line(indent, &format!("val {var} = SecureTextField.simple(__kora_ctx, {sig}, {lbl}, {outl}, {w_raw})"), node.src_line, node.src_col);
                } else if node.kind == "TextField" && tonal {
                    let cr = corner.clone().unwrap_or_else(|| "28.0f".to_string());
                    em.emit_line(indent, &format!("val {var} = TextField.tonalSimple(__kora_ctx, {sig}, {lbl}, {ph}, {sym}, {sup}, {w_raw}, {cr})"), node.src_line, node.src_col);
                } else {
                    em.emit_line(indent, &format!("val {var} = {}.simple(__kora_ctx, {sig}, {lbl}, {ph}, {sym}, {sup}, {w_raw})", node.kind), node.src_line, node.src_col);
                }
            }
            h_size = true;
            h_corner = true;
        }
        "ScrollField" => {
            let st = get("state").unwrap_or("null");
            let lbl = get("label").unwrap_or("\"\"");
            let unit = get("unit").unwrap_or("\"\"");
            let w = get("width").map(ensure_f32_literal).unwrap_or_else(|| "96.0f".to_string());
            em.emit_line(indent, &format!("val {var} = ScrollField.create(__kora_ctx, {st}, {lbl}, {unit}, {w})"), node.src_line, node.src_col);
            h_size = true;
        }
        "Divider" => {
            let ov = get("bg").or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_OUTLINE_VARIANT");
            let thick = get("thickness").map(ensure_f32_literal).unwrap_or_else(|| "1.0f".to_string());
            let ins_s = get("insetStart").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let ins_e = get("insetEnd").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let m = if get("orientation") == Some("vertical") { "vertical" } else { "horizontal" };
            em.emit_line(indent, &format!("val {var} = Divider.{m}(__kora_ctx, {thick}, {ins_s}, {ins_e}, {role}, {ov})"), node.src_line, node.src_col);
            h_bg = true;
        }
        "Badge" => {
            let (bg_role, fg_role) = if let Some(r) = get("role") {
                (map_color_role(r), paired_on_role(r))
            } else if tonal {
                ("Md3eStyle.ROLE_PRIMARY_CONTAINER", "Md3eStyle.ROLE_ON_PRIMARY_CONTAINER")
            } else {
                ("Md3eStyle.ROLE_ERROR", "Md3eStyle.ROLE_ON_ERROR")
            };
            let ov = get("bg").or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            if let Some(cnt) = get("count") {
                let mx = get("maxValue").unwrap_or("99");
                em.emit_line(indent, &format!("val {var} = Badge.count(__kora_ctx, {cnt}, {mx}, {bg_role}, {fg_role}, {ov})"), node.src_line, node.src_col);
            } else if get("label").is_some() || get("text").is_some() {
                let lbl = get("label").or_else(|| get("text")).map(rewrite_theme_expr).unwrap();
                em.emit_line(indent, &format!("val {var} = Badge.label(__kora_ctx, {lbl}, {bg_role}, {fg_role}, {ov})"), node.src_line, node.src_col);
            } else {
                let sz = get("size").map(ensure_f32_literal).unwrap_or_else(|| "6.0f".to_string());
                em.emit_line(indent, &format!("val {var} = Badge.dot(__kora_ctx, {sz}, {bg_role}, {ov})"), node.src_line, node.src_col);
            }
            h_bg = true;
        }
        "BadgedBox" => {
            let anc = get("anchor").unwrap_or("null");
            let bdg = get("badge").unwrap_or("null");
            let ox = get("offsetX").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let oy = get("offsetY").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            em.emit_line(indent, &format!("val {var} = BadgedBox.create(__kora_ctx, {anc}, {bdg}, {ox}, {oy})"), node.src_line, node.src_col);
        }
        "Scrim" => {
            let a = get("alpha").map(ensure_f32_literal).unwrap_or_else(|| "0.32f".to_string());
            let vis = get("visible").unwrap_or("true");
            let ov = get("color").or_else(|| get("bg")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            let oc = get_handler("onDismiss").unwrap_or_else(|| clk.clone());
            em.emit_line(indent, &format!("val {var} = Scrim.create(__kora_ctx, {a}, {vis}, {ov}, {oc})"), node.src_line, node.src_col);
            h_click = true;
        }
        "DragHandle" => {
            let w = get("width").map(ensure_f32_literal).unwrap_or_else(|| "32.0f".to_string());
            let h = get("height").map(ensure_f32_literal).unwrap_or_else(|| "4.0f".to_string());
            let vp = get("vPad").map(ensure_f32_literal).unwrap_or_else(|| "22.0f".to_string());
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE_VARIANT");
            let ov = get("color").map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            em.emit_line(indent, &format!("val {var} = DragHandle.create(__kora_ctx, {w}, {h}, {vp}, {role}, {ov})"), node.src_line, node.src_col);
            h_size = true;
        }
        "VerticalDragHandle" => {
            let w = get("width").map(ensure_f32_literal).unwrap_or_else(|| "4.0f".to_string());
            let h = get("height").map(ensure_f32_literal).unwrap_or_else(|| "32.0f".to_string());
            let hp = get("hPad").map(ensure_f32_literal).unwrap_or_else(|| "22.0f".to_string());
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_ON_SURFACE_VARIANT");
            let ov = get("color").map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            em.emit_line(indent, &format!("val {var} = VerticalDragHandle.create(__kora_ctx, {w}, {h}, {hp}, {role}, {ov})"), node.src_line, node.src_col);
            h_size = true;
        }
        "Spacer" => {
            let h = get("height").or_else(|| get("size")).map(ensure_f32_literal).unwrap_or_else(|| "8.0f".to_string());
            let w = get("width").or_else(|| get("size")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            let wt = get("weight").map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
            em.emit_line(indent, &format!("val {var} = KoraLayout.spacer(__kora_ctx, {w}, {h}, {wt})"), node.src_line, node.src_col);
            h_size = true;
        }
        "LinearWavyProgress" => {
            let thick = get("thick").unwrap_or("false");
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY");
            let tr = get("trackRole").map(map_color_role).unwrap_or("Md3eStyle.ROLE_SECONDARY_CONTAINER");
            if let Some(p) = get_val("progress").or_else(|| get_val("value")) {
                em.emit_line(indent, &format!("val {var} = LinearWavyProgress.determinate(__kora_ctx, {}, {thick}, {role}, {tr})", ensure_f32_literal(&p)), node.src_line, node.src_col);
            } else {
                em.emit_line(indent, &format!("val {var} = LinearWavyProgress.indeterminate(__kora_ctx, {thick}, {role}, {tr})"), node.src_line, node.src_col);
            }
        }
        "CircularWavyProgress" => {
            let sz = get("size").map(ensure_f32_literal).unwrap_or_else(|| "48.0f".to_string());
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY");
            let tr = get("trackRole").map(map_color_role).unwrap_or("Md3eStyle.ROLE_SECONDARY_CONTAINER");
            if let Some(p) = get_val("progress").or_else(|| get_val("value")) {
                em.emit_line(indent, &format!("val {var} = CircularWavyProgress.determinate(__kora_ctx, {}, {sz}, {role}, {tr})", ensure_f32_literal(&p)), node.src_line, node.src_col);
            } else {
                em.emit_line(indent, &format!("val {var} = CircularWavyProgress.indeterminate(__kora_ctx, {sz}, {role}, {tr})"), node.src_line, node.src_col);
            }
            h_size = true;
        }
        "LinearProgressIndicator" => {
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY");
            let tr = get("trackRole").map(map_color_role).unwrap_or("Md3eStyle.ROLE_SECONDARY_CONTAINER");
            if let Some(p) = get_val("progress").or_else(|| get_val("value")) {
                em.emit_line(indent, &format!("val {var} = LinearProgressIndicator.determinate(__kora_ctx, {}, 4.0f, {role}, {tr})", ensure_f32_literal(&p)), node.src_line, node.src_col);
            } else {
                em.emit_line(indent, &format!("val {var} = LinearProgressIndicator.indeterminate(__kora_ctx, 4.0f, {role}, {tr})"), node.src_line, node.src_col);
            }
        }
        "CircularProgressIndicator" => {
            let sz = get("size").map(ensure_f32_literal).unwrap_or_else(|| "48.0f".to_string());
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_PRIMARY");
            let tr = get("trackRole").map(map_color_role).unwrap_or("Md3eStyle.ROLE_SECONDARY_CONTAINER");
            if let Some(p) = get_val("progress").or_else(|| get_val("value")) {
                em.emit_line(indent, &format!("val {var} = CircularProgressIndicator.determinate(__kora_ctx, {}, {sz}, 4.0f, {role}, {tr})", ensure_f32_literal(&p)), node.src_line, node.src_col);
            } else {
                em.emit_line(indent, &format!("val {var} = CircularProgressIndicator.indeterminate(__kora_ctx, {sz}, 4.0f, {role}, {tr})",), node.src_line, node.src_col);
            }
            h_size = true;
        }
        "LoadingIndicator" | "ContainedLoadingIndicator" => {
            let sz = get("size").or_else(|| get("width")).or_else(|| get("height")).map(ensure_f32_literal).unwrap_or_else(|| "48.0f".to_string());
            let role = get("role").map(map_color_role).unwrap_or(if node.kind == "ContainedLoadingIndicator" { "Md3eStyle.ROLE_ON_PRIMARY_CONTAINER" } else { "Md3eStyle.ROLE_PRIMARY" });
            let ov = get("fg").or_else(|| get("color")).map(rewrite_theme_expr).unwrap_or_else(|| "0".to_string());
            if let Some(p) = get("progress").or_else(|| get("value")) {
                if node.kind == "ContainedLoadingIndicator" {
                    em.emit_line(indent, &format!("val {var} = ContainedLoadingIndicator.createDeterminate(__kora_ctx, {}, {sz}, {role}, Md3eStyle.ROLE_PRIMARY_CONTAINER)", ensure_f32_literal(p)), node.src_line, node.src_col);
                } else {
                    em.emit_line(indent, &format!("val {var} = LoadingIndicator.createDeterminate(__kora_ctx, {}, {sz}, {role}, {ov})", ensure_f32_literal(p)), node.src_line, node.src_col);
                }
            } else if node.kind == "ContainedLoadingIndicator" {
                em.emit_line(indent, &format!("val {var} = ContainedLoadingIndicator.create(__kora_ctx, {sz}, {role}, Md3eStyle.ROLE_PRIMARY_CONTAINER, {ov}, 0)"), node.src_line, node.src_col);
            } else {
                em.emit_line(indent, &format!("val {var} = LoadingIndicator.create(__kora_ctx, {sz}, {role}, {ov})"), node.src_line, node.src_col);
            }
            h_size = true;
        }
        "ListItem" => {
            let hl = get("headline").or_else(|| get("title")).or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let sup = get("supporting").unwrap_or("\"\"");
            let ovl = get("overline").unwrap_or("\"\"");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let av = get("avatarText").unwrap_or("\"\"");
            let ts = get("trailingSymbol").unwrap_or("-1");
            let tt = get("trailingText").unwrap_or("\"\"");
            let sel = get("selected").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = ListItem.create(__kora_ctx, {hl}, {sup}, {ovl}, {sym}, {av}, {ts}, {tt}, {sel}, {enabled}, {clk}, null)"), node.src_line, node.src_col);
            h_click = true;
        }
        "SegmentedListItem" => {
            let idx = get("index").unwrap_or("0");
            let cnt = get("count").unwrap_or("1");
            let hl = get("headline").or_else(|| get("title")).or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let sup = get("supporting").unwrap_or("\"\"");
            let ovl = get("overline").unwrap_or("\"\"");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let av = get("avatarText").unwrap_or("\"\"");
            let ts = get("trailingSymbol").unwrap_or("-1");
            let tt = get("trailingText").unwrap_or("\"\"");
            let sel = get("selected").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = SegmentedListItem.create(__kora_ctx, {idx}, {cnt}, {hl}, {sup}, {ovl}, {sym}, {av}, {ts}, {tt}, {sel}, {enabled}, {clk})"), node.src_line, node.src_col);
            h_click = true;
        }
        "Carousel" => {
            let st = get("state").unwrap_or("null");
            let h = get("height").map(ensure_f32_literal).unwrap_or_else(|| "200.0f".to_string());
            let iw = get("itemWidth").map(ensure_f32_literal).unwrap_or_else(|| "220.0f".to_string());
            let gp = spacing.clone().unwrap_or_else(|| "8.0f".to_string());
            let cr = corner.clone().unwrap_or_else(|| "28.0f".to_string());
            let dots = get("showDots").unwrap_or("true");
            let pd = pad.clone().unwrap_or_else(|| "16.0f".to_string());
            em.emit_line(indent, &format!("val {var} = Carousel.create(__kora_ctx, {st}, {h}, {iw}, {gp}, {cr}, {dots}, {pd})"), node.src_line, node.src_col);
            h_size = true; h_gap = true; h_corner = true; h_pad = true;
        }
        "PullToRefresh" => {
            let st = get("state").unwrap_or("null");
            let th = get("threshold").map(ensure_f32_literal).unwrap_or_else(|| "80.0f".to_string());
            let mp = get("maxPull").map(ensure_f32_literal).unwrap_or_else(|| "128.0f".to_string());
            let isz = get("indicatorSize").map(ensure_f32_literal).unwrap_or_else(|| "44.0f".to_string());
            em.emit_line(indent, &format!("val {var} = PullToRefresh.create(__kora_ctx, {st}, {th}, {mp}, {isz}, null)"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "SwipeToDismissBox" => {
            let st = get("state").unwrap_or("null");
            em.emit_line(indent, &format!("val {var} = SwipeToDismissBox.create(__kora_ctx, {st})"), node.src_line, node.src_col);
            need_children_scope = !node.children.is_empty();
        }
        "NavigationBar" => {
            let items = get("items").unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            em.emit_line(indent, &format!("val {var} = NavigationBar.create(__kora_ctx, {items}, {sel}, {on_select})"), node.src_line, node.src_col);
        }
        "ShortNavigationBar" => {
            let items = get("items").unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            let horiz = get("horizontal").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = ShortNavigationBar.create(__kora_ctx, {items}, {sel}, {horiz}, {on_select})"), node.src_line, node.src_col);
        }
        "FloatingNavigationBar" => {
            let items = get("items").unwrap_or("null");
            let sel = get_val("selected").unwrap_or_else(|| "0".to_string());
            let horiz = get("horizontal").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = FloatingNavigationBar.create(__kora_ctx, {items}, {sel}, {horiz}, {on_select})"), node.src_line, node.src_col);
        }
        "NavigationRail" => {
            let items = get("items").unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            let fi = get("fabIcon").or_else(|| get("symbol")).unwrap_or("-1");
            let of = get_handler("onFabClick").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = NavigationRail.create(__kora_ctx, {items}, {sel}, {fi}, {on_select}, {of})"), node.src_line, node.src_col);
        }
        "WideNavigationRail" => {
            let items = get("items").unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            let exp = get("expanded").unwrap_or("false");
            let fi = get("fabIcon").unwrap_or("-1");
            let fl = get("fabLabel").unwrap_or("\"\"");
            let of = get_handler("onFabClick").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = WideNavigationRail.create(__kora_ctx, {items}, {sel}, {exp}, {fi}, {fl}, {on_select}, {of})"), node.src_line, node.src_col);
        }
        "TabRow" => {
            let tabs = get("tabs").or_else(|| get("items")).unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            let m = match get("variant") {
                Some("secondary") => "createSecondary",
                Some("scrollable") => "createPrimaryScrollable",
                _ => "createPrimary",
            };
            em.emit_line(indent, &format!("val {var} = TabRow.{m}(__kora_ctx, {tabs}, {sel}, {on_select})"), node.src_line, node.src_col);
        }
        "FloatingToolbar" => {
            let actions = get("actions").or_else(|| get("items")).unwrap_or("null");
            let vib = get("vibrant").unwrap_or("false");
            let vert = get("vertical").unwrap_or("false");
            let fi = get("fabIcon").unwrap_or("-1");
            let oa = get_handler("onAction").unwrap_or_else(|| "null".to_string());
            let of = get_handler("onFabClick").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = FloatingToolbar.create(__kora_ctx, {actions}, {vib}, {vert}, {fi}, {oa}, {of})"), node.src_line, node.src_col);
        }
        "DockedToolbar" => {
            let actions = get("actions").or_else(|| get("items")).unwrap_or("null");
            let fi = get("fabIcon").unwrap_or("-1");
            let oa = get_handler("onAction").unwrap_or_else(|| "null".to_string());
            let of = get_handler("onFabClick").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = DockedToolbar.create(__kora_ctx, {actions}, {fi}, DockedToolbar.FAB_NONE, {oa}, {of})"), node.src_line, node.src_col);
        }
        "AppBar" => {
            let title = get("title").or_else(|| get("text")).map(rewrite_theme_expr).unwrap_or_else(|| "\"\"".to_string());
            let sub = get("subtitle").unwrap_or("\"\"");
            let ni = get("navIcon").or_else(|| get("symbol")).unwrap_or("-1");
            let ai = get("actionIcons").unwrap_or("null");
            let on = get_handler("onNavClick").unwrap_or_else(|| "null".to_string());
            let oa = get_handler("onAction").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = AppBar.create(__kora_ctx, {title}, AppBar.SMALL, {sub}, {ni}, {ai}, {on}, {oa})"), node.src_line, node.src_col);
        }
        "SearchBar" => {
            let hint = get("hint").or_else(|| get("placeholder")).unwrap_or("\"Search\"");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("Symbol.ACCOUNT_CIRCLE");
            let sug = get("suggestions").unwrap_or("null");
            let oq = get_handler("onQuery").unwrap_or_else(|| on_change.clone());
            em.emit_line(indent, &format!("val {var} = SearchBar.create(__kora_ctx, {hint}, {sym}, {sug}, {oq}, {clk})"), node.src_line, node.src_col);
            h_click = true;
        }
        "ModalBottomSheet" => {
            let body = get("body").or_else(|| get("content")).unwrap_or("-1");
            let pf = get("partialFraction").map(ensure_f32_literal).unwrap_or_else(|| "0.5f".to_string());
            let ef = get("expandedFraction").map(ensure_f32_literal).unwrap_or_else(|| "0.88f".to_string());
            let od = get_handler("onDismiss").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = ModalBottomSheet.create(__kora_ctx, {body}, {pf}, {ef}, {od})"), node.src_line, node.src_col);
        }
        "AlertDialog" => {
            let title = get("title").unwrap_or("\"\"");
            let body = get("body").or_else(|| get("text")).unwrap_or("\"\"");
            let ok = get("confirmLabel").unwrap_or("\"OK\"");
            let cancel = get("dismissLabel").unwrap_or("\"Cancel\"");
            let sym = get("symbol").or_else(|| get("icon")).unwrap_or("-1");
            let oc = get_handler("onConfirm").unwrap_or_else(|| "null".to_string());
            let od = get_handler("onDismiss").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = AlertDialog.create(__kora_ctx, {title}, {body}, {ok}, {cancel}, {sym}, {oc}, {od})"), node.src_line, node.src_col);
        }
        "SnackbarHost" => {
            em.emit_line(indent, &format!("val {var} = SnackbarHost.create(__kora_ctx)"), node.src_line, node.src_col);
        }
        "Menu" => {
            let items = get("items").or_else(|| get("options")).unwrap_or("null");
            let exp = get("expanded").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = KoraMenu.create(__kora_ctx, {items}, KoraMenu.STANDARD, {exp}, {on_select})"), node.src_line, node.src_col);
        }
        "ExposedDropdownMenu" => {
            let lbl = get("label").unwrap_or("\"\"");
            let opts = get("options").or_else(|| get("items")).unwrap_or("null");
            let sel = get("selected").unwrap_or("0");
            em.emit_line(indent, &format!("val {var} = ExposedDropdownMenu.create(__kora_ctx, {lbl}, {opts}, {sel}, {on_select})"), node.src_line, node.src_col);
        }
        "Tooltip" => {
            let caret = get("showCaret").unwrap_or("true");
            let vis = get("visible").unwrap_or("true");
            if let Some(title) = get("title") {
                let body = get("body").or_else(|| get("text")).unwrap_or("\"\"");
                let al = get("actionLabel").unwrap_or("\"\"");
                let oa = get_handler("onAction").unwrap_or_else(|| "null".to_string());
                em.emit_line(indent, &format!("val {var} = Tooltip.rich(__kora_ctx, {title}, {body}, {al}, {oa}, {vis}, {caret})"), node.src_line, node.src_col);
            } else {
                let txt = get("text").unwrap_or("\"\"");
                em.emit_line(indent, &format!("val {var} = Tooltip.plain(__kora_ctx, {txt}, {vis}, {caret})"), node.src_line, node.src_col);
            }
        }
        "DatePicker" => {
            let emb = get("embedded").unwrap_or("false");
            let fn_name = if get("range") == Some("true") { "createRange" } else { "create" };
            em.emit_line(indent, &format!("val {var} = DatePicker.{fn_name}(__kora_ctx, {on_select}, {emb})"), node.src_line, node.src_col);
        }
        "TimePicker" => {
            let hr = get("hour").unwrap_or("9");
            let mn = get("minute").unwrap_or("30");
            let h24 = get("is24Hour").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = TimePicker.create(__kora_ctx, TimePicker.MODE_DIAL, {hr}, {mn}, {h24}, {on_change})"), node.src_line, node.src_col);
        }
        "InteractiveScrollbar" => {
            let od = get_handler("onDrag").unwrap_or_else(|| "null".to_string());
            em.emit_line(indent, &format!("val {var} = InteractiveScrollbar.create(__kora_ctx, {od})"), node.src_line, node.src_col);
        }
        "Scaffold" => {
            let tb = get("topBar").unwrap_or("-1");
            let bb = get("bottomBar").unwrap_or("-1");
            let fb = get("fab").unwrap_or("-1");
            let sn = get("snackbarHost").unwrap_or("-1");
            let ct = get("content").unwrap_or("-1");
            let role = get("role").map(map_color_role).unwrap_or("Md3eStyle.ROLE_BACKGROUND");
            let ap = get("autoPadding").unwrap_or("true");
            em.emit_line(indent, &format!("val {var} = Scaffold.create(__kora_ctx, {tb}, {bb}, {fb}, Scaffold.FAB_END, {sn}, {ct}, {role}, {ap})"), node.src_line, node.src_col);
        }
        "Label" => {
            let ct = get("content").unwrap_or("-1");
            let txt = get("text").or_else(|| get("label")).unwrap_or("\"\"");
            let pers = get("persistent").unwrap_or("false");
            em.emit_line(indent, &format!("val {var} = Label.create(__kora_ctx, {ct}, {txt}, {pers}, Label.POS_ABOVE)"), node.src_line, node.src_col);
        }
        _ => {
            em.emit_line(indent, &format!("val {var} = __pool.alloc({})", def.node_kind), node.src_line, node.src_col);
        }
    }

    // Apply layout/visual modifier properties on nodes that didn't already consume them in factory call.
    if !h_gap && let Some(sp) = spacing {
        em.emit_line(indent, &format!("__pool.gap[{var}] = __kora_ctx.dp({sp})"), node.src_line, node.src_col);
    }
    if !h_pad && let Some(pd) = pad {
        em.emit_line(indent, &format!("__pool.setPaddingAll({var}, __kora_ctx.dp({pd}))"), node.src_line, node.src_col);
    }
    if get("padL").is_some() || get("padT").is_some() || get("padR").is_some() || get("padB").is_some() || get("padH").is_some() || get("padV").is_some() {
        let pl = get("padL").or_else(|| get("padH")).or_else(|| get("padding")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
        let pt = get("padT").or_else(|| get("padV")).or_else(|| get("padding")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
        let pr = get("padR").or_else(|| get("padH")).or_else(|| get("padding")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
        let pb = get("padB").or_else(|| get("padV")).or_else(|| get("padding")).map(ensure_f32_literal).unwrap_or_else(|| "0.0f".to_string());
        em.emit_line(
            indent,
            &format!("__pool.setPadding({var}, __kora_ctx.dp({pl}), __kora_ctx.dp({pt}), __kora_ctx.dp({pr}), __kora_ctx.dp({pb}))"),
            node.src_line,
            node.src_col,
        );
    }
    if !h_size && (get("width").is_some() || get("height").is_some()) {
        let w = format_dim_px(get("width").unwrap_or("-1.0f"));
        let h = format_dim_px(get("height").unwrap_or("-1.0f"));
        em.emit_line(indent, &format!("__pool.setSize({var}, {w}, {h})"), node.src_line, node.src_col);
    }
    if let Some(v) = get("minW") {
        em.emit_line(indent, &format!("__pool.minW[{var}] = __kora_ctx.dp({})", ensure_f32_literal(v)), node.src_line, node.src_col);
    }
    if let Some(v) = get("minH") {
        em.emit_line(indent, &format!("__pool.minH[{var}] = __kora_ctx.dp({})", ensure_f32_literal(v)), node.src_line, node.src_col);
    }
    if let Some(v) = get("maxW") {
        em.emit_line(indent, &format!("__pool.maxW[{var}] = __kora_ctx.dp({})", ensure_f32_literal(v)), node.src_line, node.src_col);
    }
    if let Some(v) = get("maxH") {
        em.emit_line(indent, &format!("__pool.maxH[{var}] = __kora_ctx.dp({})", ensure_f32_literal(v)), node.src_line, node.src_col);
    }
    if node.kind != "Spacer" && let Some(wt) = get("weight") {
        em.emit_line(indent, &format!("KoraLayout.setWeight(__kora_ctx, {var}, {})", ensure_f32_literal(wt)), node.src_line, node.src_col);
    }
    if !h_bg && matches!(node.kind.as_str(), "Column" | "Row" | "Box" | "Flow" | "Overlay") {
        if let Some(r) = get("bgRole").or_else(|| get("role")) {
            em.emit_line(indent, &format!("__pool.bgColor[{var}] = __kora_ctx.colors.{r}"), node.src_line, node.src_col);
        } else if let Some(bg) = get("bg").or_else(|| get("color")) {
            em.emit_line(indent, &format!("__pool.bgColor[{var}] = {}", rewrite_theme_expr(bg)), node.src_line, node.src_col);
        }
    }
    if !h_border && matches!(node.kind.as_str(), "Column" | "Row" | "Box" | "Flow" | "Overlay") {
        if let Some(bw) = get("strokeWidth").or_else(|| get("border")) {
            em.emit_line(indent, &format!("__pool.borderWidth[{var}] = __kora_ctx.dp({})", ensure_f32_literal(bw)), node.src_line, node.src_col);
        }
        if let Some(bc) = get("borderColor") {
            em.emit_line(indent, &format!("__pool.borderColor[{var}] = {}", rewrite_theme_expr(bc)), node.src_line, node.src_col);
        }
    }
    if !h_corner && let Some(cr) = corner {
        em.emit_line(indent, &format!("__pool.setCornerAll({var}, __kora_ctx.dp({cr}))"), node.src_line, node.src_col);
    }
    if !h_elev && let Some(el) = elev {
        em.emit_line(indent, &format!("__pool.elevation[{var}] = __kora_ctx.dp({el})"), node.src_line, node.src_col);
    }
    if node.kind != "Scrim" && let Some(a) = get("alpha") {
        em.emit_line(indent, &format!("__pool.alpha[{var}] = {}", ensure_f32_literal(a)), node.src_line, node.src_col);
    }
    if !matches!(node.kind.as_str(), "AnimatedVisibility" | "Scrim" | "Tooltip") && let Some(v) = get("visible") {
        em.emit_line(indent, &format!("__pool.setFlag({var}, NodePool.NF_VISIBLE, {})", rewrite_theme_expr(v)), node.src_line, node.src_col);
    }
    if let Some(c) = get("clip") {
        em.emit_line(indent, &format!("__pool.setFlag({var}, NodePool.NF_CLIP, {})", rewrite_theme_expr(c)), node.src_line, node.src_col);
    }
    if !h_click && (get("onClick").is_some() || get_handler("onClick").is_some()) {
        em.emit_line(indent, &format!("__pool.setFlag({var}, NodePool.NF_CLICKABLE, true)"), node.src_line, node.src_col);
        em.emit_line(indent, &format!("__pool.setClick({var}, {clk})"), node.src_line, node.src_col);
    }
    if let Some(olc) = get_handler("onLongClick") {
        em.emit_line(indent, &format!("__pool.setFlag({var}, NodePool.NF_LONG_CLICKABLE, true)"), node.src_line, node.src_col);
        em.emit_line(indent, &format!("__pool.setLongClick({var}, {olc})"), node.src_line, node.src_col);
    }
    if let Some(tag) = get("testTag") {
        em.emit_line(indent, &format!("__pool.setTag({var}, {tag})"), node.src_line, node.src_col);
    }
    if let Some(albl) = get("a11yLabel") && !matches!(node.kind.as_str(), "Icon" | "IconButton" | "IconToggleButton" | "Fab") {
        let arole = get("a11yRole").unwrap_or("\"\"");
        em.emit_line(indent, &format!("__pool.setA11y({var}, {arole}, {albl})"), node.src_line, node.src_col);
    }

    // Reactive signal bindings (`bindSignal` WITHOUT duplicate `.subscribe(...)`!).
    let all_signals: Vec<String> = em.state_names.iter().chain(em.derived_names.iter()).cloned().collect();
    if let Some(bs) = def.bind_signal {
        if let Some(prop) = get_prop(bs.prop_key) {
            let direct_sig = if prop.two_way {
                bare_ident(&prop.val)
            } else {
                bare_signal_get(&prop.val)
            };
            if let Some(sn) = direct_sig
                && em.state_names.iter().any(|s| s == sn)
            {
                em.emit_line(
                    indent,
                    &format!("{}(__kora_ctx, {var}, {sn})", bs.method),
                    node.src_line,
                    node.src_col,
                );
                bound_signal_name = Some(sn.to_string());
            } else {
                // Reactive expression on a bindable widget (e.g. `Text(f"Count: {count.get()}")`).
                let mut cb_emitted: BTreeSet<String> = BTreeSet::new();
                for sn in &all_signals {
                    if references_ident(&prop.val, sn) && cb_emitted.insert(sn.clone()) {
                        let expr_rw = rewrite_theme_expr(&prop.val);
                        let setter_call = if node.kind == "Checkbox" {
                            format!("{}(__kora_ctx, {var}, ({expr_rw} ? Checkbox.STATE_ON : Checkbox.STATE_OFF))", bs.setter)
                        } else {
                            format!("{}(__kora_ctx, {var}, {expr_rw})", bs.setter)
                        };
                        em.emit_line(
                            indent,
                            &format!("{sn}.subscribeCallback(|| => {{ {setter_call} }})"),
                            node.src_line,
                            node.src_col,
                        );
                        bound_signal_name = Some(sn.clone());
                    }
                }
            }
        }
    }

    // Surgical invalidation `.subscribe` ONLY for signals NOT already wired via `bindSignal`/`subscribeCallback`.
    let mut subscribed: BTreeSet<String> = BTreeSet::new();
    if let Some(ref bsn) = bound_signal_name {
        subscribed.insert(bsn.clone());
    }
    for p in &node.props {
        if crate::dsl::registry::is_event_key(&p.key) {
            continue;
        }
        for sn in &all_signals {
            if !subscribed.contains(sn) && references_ident(&p.val, sn) {
                subscribed.insert(sn.clone());
                em.emit_line(
                    indent,
                    &format!("{sn}.subscribe({var}, (NodePool.DF_DRAW | NodePool.DF_MEASURE))"),
                    node.src_line,
                    node.src_col,
                );
            }
        }
    }

    // Nested children wrapped in a scoped `if true:` block with `defer __kora_ctx.popParent()` so
    // sibling containers NEVER leak onto each other's parent stack.
    if need_children_scope {
        em.emit_line(indent, &format!("__kora_ctx.pushParent({var})"), node.src_line, node.src_col);
        em.emit_line(indent, "if true:", node.src_line, node.src_col);
        em.emit_line(indent + 4, "defer __kora_ctx.popParent()", node.src_line, node.src_col);
        for child in &node.children {
            emit_stmt(em, child, indent + 4);
        }
    }

    var
}

fn format_handler(h: &EventHandler) -> String {
    match h {
        EventHandler::Expr(e) => {
            let rw = rewrite_theme_expr(e);
            if rw.starts_with("||") || rw.starts_with('|') || is_bare_fn_ref(&rw) {
                rw
            } else {
                format!("|| => {{ {rw} }}")
            }
        }
        EventHandler::Block(lines) => {
            let joined = lines
                .iter()
                .map(|l| rewrite_theme_expr(l))
                .collect::<Vec<_>>()
                .join("; ");
            format!("|| => {{ {joined} }}")
        }
    }
}

fn is_bare_fn_ref(s: &str) -> bool {
    let t = s.trim();
    t == "null"
        || (!t.contains('(')
            && !t.contains(' ')
            && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.'))
}

fn rewrite_theme_expr(expr: &str) -> String {
    let pass1 = expr
        .replace("theme.colors.", "__kora_ctx.colors.")
        .replace("theme.motion.", "__kora_ctx.motionScheme.")
        .replace("theme.type.", "__kora_ctx.typeScale.");
    // Rewrite bare `colors.<role>` only at a word/non-dot boundary (never `obj.colors.`).
    let bytes = pass1.as_bytes();
    let needle = b"colors.";
    let mut out = String::with_capacity(pass1.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + needle.len() <= bytes.len() && &bytes[i..i + needle.len()] == needle {
            let left_ok = i == 0
                || (!bytes[i - 1].is_ascii_alphanumeric()
                    && bytes[i - 1] != b'_'
                    && bytes[i - 1] != b'.');
            if left_ok {
                out.push_str("__kora_ctx.colors.");
                i += needle.len();
                continue;
            }
        }
        let ch = pass1[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn map_color_role(role: &str) -> &'static str {
    lookup_color_role(role)
        .map(|r| r.role_const)
        .unwrap_or("Md3eStyle.ROLE_ON_SURFACE")
}

fn paired_on_role(role: &str) -> &'static str {
    lookup_color_role(role)
        .map(|r| r.on_const)
        .unwrap_or("Md3eStyle.ROLE_ON_SURFACE")
}

fn map_type_role(style: &str) -> &'static str {
    lookup_type_role(style).unwrap_or("Md3eStyle.TYPE_BODY_MEDIUM")
}

fn format_dp_or_sentinel(raw: &str) -> String {
    let t = raw.trim();
    if t == "-1" || t == "-1.0" || t == "-1.0f" || t == "wrap" {
        "-1.0f".to_string()
    } else if t == "-2" || t == "-2.0" || t == "-2.0f" || t == "fill" || t == "match" {
        "-2.0f".to_string()
    } else {
        ensure_f32_literal(t)
    }
}

fn format_dim_px(raw: &str) -> String {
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
        format!("{t}.0f")
    } else if t.parse::<f64>().is_ok() && !t.ends_with('f') && !t.ends_with('F') {
        format!("{t}f")
    } else {
        rewrite_theme_expr(t)
    }
}
