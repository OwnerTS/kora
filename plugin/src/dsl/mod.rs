//! Phase 0 (`map-foreign`) `.kora` declarative DSL pipeline.
//!
//! Lex -> Parse (multi-error recovery) -> Validate -> Emit retained GL-26 + SourceMap.

pub mod ast;
pub mod codegen;
pub mod diagnostics;
pub mod lexer;
pub mod parser;
pub mod registry;

use crate::cbor::{cbor_array, cbor_kv_str, cbor_kv_uint, cbor_map, cbor_str};
use crate::options::PluginOptions;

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

pub fn map_kora_file(path: &str, text: &str, opts: PluginOptions) -> Result<MapResult, String> {
    let parsed = parser::parse_kora_file(path, text, opts.strict_tokens, opts.strict_ripples);
    if !parsed.hard_errors.is_empty() {
        return Err(parsed.hard_errors.join("\n"));
    }
    let (code, mappings) = codegen::emit_kora_file(&parsed.file, opts.minify_kora);
    Ok(MapResult {
        code,
        mappings,
        diagnostics: parsed.diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbor::decode;

    #[test]
    fn maps_nested_kora_with_bind_signal_no_duplicate_subscribe() {
        let src = r#"package kora.catalog
@kora_preview(name="Pulse")
component PulseCard(title: String):
    state expanded: bool = false
    state progress: f32 = 0.5f
    state status: String = "Ready"
    state count: i32 = 0
    Surface(tonal=true, corner=24, elevation=2):
        Column(gap=12, padding=16):
            Text(status.get(), style=titleMediumEmp, role=onSurface)
            Text(f"Count: {count.get()}", style=bodyMedium)
            Text("count", style=bodySmall)
            Switch(checked=expanded.get(), label="Details")
            LinearWavyProgress(progress.get())
            Button("Add", variant=tonal, shape=square, onClick: count.set(count.get() + 1))
"#;
        let res = map_kora_file("Pulse.kora", src, PluginOptions::default()).expect("map failed");
        assert!(res.code.contains("Text.bindSignal(__kora_ctx,"));
        assert!(res.code.contains("Switch.bindSignal(__kora_ctx,"));
        assert!(res.code.contains("LinearWavyProgress.bindSignal(__kora_ctx,"));
        // Reactive expression uses subscribeCallback!
        assert!(res.code.contains("count.subscribeCallback(|| => { Text.setText(__kora_ctx,"));
        // NO duplicate `.subscribe` for already-bound signals!
        assert!(!res.code.contains("expanded.subscribe("));
        assert!(!res.code.contains("progress.subscribe("));
        assert!(!res.code.contains("status.subscribe("));
        assert!(!res.code.contains("count.subscribe("));
        // Button uses Button.SHAPE_SQUARE, NOT `__pool.shapeId`!
        assert!(res.code.contains("Button.SHAPE_SQUARE"));
        assert!(!res.code.contains("shapeId"));
        // Inline event lambda lowered cleanly!
        assert!(res.code.contains("|| => { count.set(count.get() + 1) }"));
        // Every pushParent is immediately paired with defer popParent!
        assert!(res.code.contains("defer __kora_ctx.popParent()"));
        assert!(res.diagnostics.is_empty(), "unexpected diags: {:?}", res.diagnostics.len());
    }

    #[test]
    fn multi_root_wraps_with_kora_layout_column_and_defer() {
        let src = r#"component TwoRoots():
    Text("One")
    Text("Two")
"#;
        let res = map_kora_file("TwoRoots.kora", src, PluginOptions::default()).expect("map failed");
        assert!(res.code.contains("KoraLayout.column(__kora_ctx, 0.0f, 0.0f, NodePool.AL_START, null)"));
        assert!(res.code.contains("__kora_ctx.pushParent(__n0)"));
        assert!(res.code.contains("defer __kora_ctx.popParent()"));
        assert!(!res.code.contains("__pool.alloc(NodePool.NK_COLUMN)"));
    }

    #[test]
    fn button_and_chip_are_leaf_widgets() {
        assert!(!registry::lookup_widget("Button").unwrap().is_container);
        assert!(!registry::lookup_widget("Chip").unwrap().is_container);
        let src = "component X:\n    Button(\"Go\"):\n        Text(\"Orphan\")\n";
        assert!(map_kora_file("x.kora", src, PluginOptions::default()).is_err());
    }

    #[test]
    fn column_main_align_and_cross_align_map_accurately() {
        let src = r#"component LayoutCheck():
    Column(gap=8, align=spaceBetween, crossAlign=center, bg=theme.colors.surfaceContainer, border=1, borderColor=theme.colors.outlineVariant):
        Row(gap=4, align=end, crossAlign=start):
            Spacer(4)
"#;
        let res = map_kora_file("l.kora", src, PluginOptions::default()).expect("map failed");
        assert!(res.code.contains("KoraLayout.column(__kora_ctx, 8.0f, 0.0f, NodePool.AL_CENTER, null)"));
        assert!(res.code.contains("__pool.mainAlign[__n0] = NodePool.AL_SPACE_BETWEEN"));
        assert!(res.code.contains("__pool.bgColor[__n0] = __kora_ctx.colors.surfaceContainer"));
        assert!(res.code.contains("__pool.borderWidth[__n0] = __kora_ctx.dp(1.0f)"));
        assert!(res.code.contains("KoraLayout.row(__kora_ctx, 4.0f, 0.0f, NodePool.AL_END, NodePool.AL_START, null)"));
    }

    #[test]
    fn control_flow_derived_two_way_and_custom_components() {
        let src = r#"package kora.demo
component ChipBadge(label: String):
    Badge(label, role=primaryContainer)

component Dashboard(items: ArrayList):
    state enabled: bool = true
    state sliderVal: f32 = 0.5f
    derived doubled: f32 = sliderVal.get() * 2.0f
    Column(gap=8):
        ChipBadge(label="New")
        if enabled.get():
            Slider(value <=> sliderVal)
        else:
            Text("Disabled")
        for item in items:
            Text(item)
        when enabled.get():
            true -> Text("ON")
            else -> Text("OFF")
"#;
        let res = map_kora_file("dash.kora", src, PluginOptions::default()).expect("map failed");
        assert!(res.code.contains("ComputedF32(|| => { return sliderVal.get() * 2.0f })"));
        assert!(res.code.contains("sliderVal.subscribeCallback(|| => { doubled.invalidate() })"));
        assert!(res.code.contains("val __n1 = ChipBadge(label = \"New\")"));
        assert!(res.code.contains("if enabled.get():"));
        assert!(res.code.contains("Slider.bindSignal(__kora_ctx,"));
        assert!(res.code.contains("for item in items:"));
        assert!(res.code.contains("when enabled.get():"));
        assert!(res.code.contains("true ->"));
        assert!(res.code.contains("else ->"));
        assert!(res.code.contains("FloatComputer"));
    }

    #[test]
    fn emits_fuzzy_diagnostics_for_typos_md2_and_hex_colors() {
        let src = r#"component Diags():
    Column(gap=4):
        Icon(symbol=Symbol.WAND_STARZ)
        Icon(symbol=Icons.Default.ExpandMore)
        Text("Hi", style=bodMedium, role=primry, bogusProp=1)
        Surface(bg=0xFF6750A4, ripple=true):
            Spacer(4)
"#;
        let res = map_kora_file("diags.kora", src, PluginOptions::default()).expect("warnings only");
        let parsed: Vec<_> = res.diagnostics.iter().map(|b| decode(b).unwrap()).collect();
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA003") && d.get_str("help").unwrap_or("").contains("WAND_STARS")));
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA003") && d.get_str("message").unwrap_or("").contains("MD2")));
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA003") && d.get_str("message").unwrap_or("").contains("bogusProp")));
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA008")));
        assert!(parsed.iter().any(|d| d.get_str("code") == Some("KORA011") && d.get_str("message").unwrap_or("").contains("primary")));
    }

    #[test]
    fn widget_registry_has_over_45_widgets() {
        assert!(registry::WIDGET_DEFS.len() >= 45, "got {}", registry::WIDGET_DEFS.len());
    }

    #[test]
    fn card_unsupported_props_warn_instead_of_silently_dropping() {
        let src = "component C():\n    Card(role=primaryContainer, bg=0xFF123456):\n        Text(\"Hi\")\n";
        let res = map_kora_file("c.kora", src, PluginOptions::default()).expect("should warn");
        let msgs: Vec<_> = res
            .diagnostics
            .iter()
            .map(|b| decode(b).unwrap().get_str("message").unwrap().to_string())
            .collect();
        assert!(msgs.iter().any(|m| m.contains("Unsupported property 'role' on widget 'Card'")));
        assert!(msgs.iter().any(|m| m.contains("Unsupported property 'bg' on widget 'Card'")));
    }

    #[test]
    fn merges_user_imports_into_single_nested_block() {
        let src = "package kora.test\nimport kora.gfx: Symbol\nimport kora.core: KoraContext\ncomponent A():\n    Icon(symbol=Symbol.HOME)\n";
        let res = map_kora_file("a.kora", src, PluginOptions::default()).expect("ok");
        assert_eq!(res.code.matches("import:").count(), 1);
        assert_eq!(res.code.matches("Symbol").count(), 2); // import + usage
        assert!(!res.code.contains("import kora.gfx:"));
    }

    #[test]
    fn binds_all_ten_signal_widgets_without_duplicate_subscribe() {
        let src = r#"component AllSignals():
    state sTxt: String = "a"
    state sBool: bool = true
    state sF: f32 = 0.4f
    state sI: i32 = 1
    Column(gap=6):
        Text(sTxt.get())
        ToggleButton("T", checked <=> sBool)
        Checkbox(checked <=> sBool, label="C")
        Switch(checked <=> sBool, label="S")
        Slider(value <=> sF)
        CenteredSlider(value <=> sF)
        VerticalSlider(value <=> sF)
        LinearWavyProgress(progress <=> sF)
        CircularWavyProgress(progress <=> sF)
        FloatingNavigationBar(items=null, selected <=> sI)
"#;
        let res = map_kora_file("all_sig.kora", src, PluginOptions::default()).expect("ok");
        for call in [
            "Text.bindSignal(__kora_ctx,",
            "ToggleButton.bindSignal(__kora_ctx,",
            "Checkbox.bindSignal(__kora_ctx,",
            "Switch.bindSignal(__kora_ctx,",
            "Slider.bindSignal(__kora_ctx,",
            "CenteredSlider.bindSignal(__kora_ctx,",
            "VerticalSlider.bindSignal(__kora_ctx,",
            "LinearWavyProgress.bindSignal(__kora_ctx,",
            "CircularWavyProgress.bindSignal(__kora_ctx,",
            "FloatingNavigationBar.bindSignal(__kora_ctx,",
        ] {
            assert!(res.code.contains(call), "missing {call} in:\n{}", res.code);
        }
        // Two-way bindings must pass `.get()` to factory constructors (not raw Signal objects!).
        assert!(res.code.contains("Switch.create(__kora_ctx, sBool.get(),"));
        assert!(res.code.contains("Slider.create(__kora_ctx, sF.get(),"));
        assert!(res.code.contains("LinearWavyProgress.determinate(__kora_ctx, sF.get(),"));
        assert!(res.code.contains("FloatingNavigationBar.create(__kora_ctx, null, sI.get(),"));
        assert!(!res.code.contains(".subscribe("));
    }

    #[test]
    fn reactive_expr_ignores_string_mention_of_signal() {
        let src = r#"component StrNoSub():
    state count: i32 = 0
    Text("count")
"#;
        let res = map_kora_file("s.kora", src, PluginOptions::default()).expect("ok");
        assert!(!res.code.contains("count.subscribe"));
        assert!(!res.code.contains("count.bindSignal"));
    }

    #[test]
    fn emits_navigation_overlays_inputs_and_containers() {
        let src = r#"component KitchenSink(items: ArrayList, adapter: KeyedAdapter, st: TextFieldState, cs: CarouselState):
    Column(gap=8):
        AppBar("Title", symbol=Symbol.MENU)
        SearchBar(hint="Find", symbol=Symbol.SEARCH)
        TabRow(tabs=items, variant=secondary)
        FloatingToolbar(actions=items, vibrant=true)
        DockedToolbar(actions=items)
        NavigationBar(items=items)
        NavigationRail(items=items, fabIcon=Symbol.ADD)
        WideNavigationRail(items=items, expanded=true)
        TextField(state=st, tonal=true)
        OutlinedTextField(state=st)
        SecureTextField(state=st, outlined=true)
        ListItem("Item", supporting="Sub", symbol=Symbol.STAR)
        SegmentedListItem("Row", index=0, count=2)
        Carousel(state=cs, height=180)
        ModalBottomSheet(body=-1)
        AlertDialog("Hi", body="Msg")
        SnackbarHost()
        Menu(items=items)
        ExposedDropdownMenu("Pick", options=items)
        Tooltip("Hint")
        DatePicker(embedded=true)
        TimePicker(hour=10, minute=15)
        InteractiveScrollbar()
        KeyedList(adapter)
        KeyedGrid(adapter, columns=3)
        Pager(adapter)
        AnimatedVisibility(true, mode=slideVert):
            Text("Shown")
        Flow(hGap=6, vGap=6):
            Chip("Filter", variant=elevatedFilter)
            Chip("Assist", variant=assist)
        ButtonGroup(variant=connected):
            Button("A", variant=outlined)
        Fab(symbol=Symbol.ADD)
        ExtendedFab("Create", symbol=Symbol.EDIT)
        SplitButton("Save", variant=tonal)
        IconButton(symbol=Symbol.SETTINGS, variant=tonal)
        IconToggleButton(symbol=Symbol.FAVORITE, checked=true)
        ContainedLoadingIndicator(progress=0.5f)
        CircularProgressIndicator(progress=0.6f)
        LinearProgressIndicator(progress=0.7f)
        RangeSlider(start=0.2f, end=0.8f)
        RadioButton(true, label="One")
        Divider(orientation=vertical)
        DragHandle()
        VerticalDragHandle()
        Scrim(alpha=0.4f)
"#;
        let res = map_kora_file("kitchen.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.code.contains("AppBar.create("));
        assert!(res.code.contains("SearchBar.create("));
        assert!(res.code.contains("TabRow.createSecondary("));
        assert!(res.code.contains("TextField.tonal("));
        assert!(res.code.contains("OutlinedTextField.create("));
        assert!(res.code.contains("SecureTextField.create("));
        assert!(res.code.contains("Chip.elevatedFilter("));
        assert!(res.code.contains("Chip.assist("));
        assert!(res.code.contains("ButtonGroup.connected("));
        assert!(res.code.contains("AnimatedVisibility.MODE_SLIDE_VERT"));
        assert!(res.code.contains("Divider.vertical("));
        assert!(res.code.contains("KeyedGrid.create("));
    }

    #[test]
    fn emits_derived_computed_i32_and_block_event_handler() {
        let src = r#"component Counter():
    state count: i32 = 1
    derived doubled: i32 = count.get() * 2
    Column(gap=8):
        Text(f"Double: {doubled.get()}")
        Button("Inc"):
            onClick:
                val next = count.get() + 1
                count.set(next)
"#;
        let res = map_kora_file("cnt.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.code.contains("ComputedI32(|| => { return count.get() * 2 })"));
        assert!(res.code.contains("count.subscribeCallback(|| => { doubled.invalidate() })"));
        assert!(res.code.contains("doubled.subscribeCallback(|| => { Text.setText(__kora_ctx,"));
        assert!(res.code.contains("|| => { val next = count.get() + 1; count.set(next) }"));
    }

    #[test]
    fn supports_multiline_calls_and_slots_and_minify() {
        let src = r#"component CardWrap(title: String):
    Surface(role=surfaceContainer, corner=20):
        Column(gap=8):
            Text(title)

component Host():
    CardWrap(
        title="Hello"
    ):
        slot content:
            Text("Slotted")
"#;
        let res = map_kora_file("slots.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.code.contains("val __n0 = CardWrap(title = \"Hello\")"));
        assert!(res.code.contains("Text.create(__kora_ctx, \"Slotted\""));

        let min_opts = PluginOptions {
            minify_kora: true,
            ..PluginOptions::default()
        };
        let min_res = map_kora_file("slots.kora", src, min_opts).expect("ok");
        assert!(min_res.code.contains("__k0"));
        assert!(min_res.code.len() < res.code.len());
    }

    #[test]
    fn supports_if_elif_else_and_theme_motion() {
        let src = r#"component Branches(mode: i32):
    Column(gap=4):
        if mode == 0:
            Text("Zero")
        elif mode == 1:
            Text("One")
        else:
            Text("Many")
"#;
        let res = map_kora_file("br.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.code.contains("if mode == 0:"));
        assert!(res.code.contains("elif mode == 1:"));
        assert!(res.code.contains("else:"));
    }

    #[test]
    fn rejects_tabs_empty_bad_ident_and_unknown_widget_with_fuzzy_fix() {
        assert!(map_kora_file("e.kora", "", PluginOptions::default()).is_err());
        assert!(map_kora_file("t.kora", "component X:\n\tColumn()\n", PluginOptions::default()).is_err());
        assert!(map_kora_file("i.kora", "component bad$name:\n    Spacer(4)\n", PluginOptions::default()).is_err());
        assert!(map_kora_file("s.kora", "component X:\n    state h: HashMap = null\n", PluginOptions::default()).is_err());
        assert!(map_kora_file("d.kora", "component X:\n    derived s: String = \"a\"\n", PluginOptions::default()).is_err());
        let parsed = parser::parse_kora_file("u.kora", "component X:\n    Colum()\n", true, true);
        assert!(!parsed.hard_errors.is_empty());
        let diag = decode(&parsed.diagnostics[0]).unwrap();
        assert_eq!(diag.get_str("code"), Some("KORA003"));
        assert_eq!(diag.get_array("quick_fixes").unwrap()[0].get_str("new_text"), Some("Column"));
    }

    #[test]
    fn nested_ripple_emits_kora008_and_can_be_disabled() {
        let src = r#"component Nested():
    Surface(onClick=outerFn):
        Button("Inner", onClick=innerFn)
"#;
        let res = map_kora_file("r.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.diagnostics.iter().any(|b| decode(b).unwrap().get_str("code") == Some("KORA008")));

        let off = PluginOptions { strict_ripples: false, ..PluginOptions::default() };
        let res2 = map_kora_file("r.kora", src, off).expect("ok");
        assert!(!res2.diagnostics.iter().any(|b| decode(b).unwrap().get_str("code") == Some("KORA008")));
    }

    #[test]
    fn surface_padding_directions_and_minmax_and_a11y_emit() {
        let src = r#"component BoxProps():
    Surface(role=surfaceContainer, padH=16, padV=8, minW=100, maxW=400, minH=48, maxH=200, strokeWidth=1, strokeRole=outline, clip=true, alpha=0.9f, testTag="card_1", a11yLabel="Hero card", a11yRole="button"):
        Text("OK")
"#;
        let res = map_kora_file("p.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.code.contains("Surface.create(__kora_ctx, Md3eStyle.ROLE_SURFACE_CONTAINER, 22.0f, 0.0f, 1.0f, Md3eStyle.ROLE_OUTLINE"));
        assert!(res.code.contains("__pool.setPadding(__n0, __kora_ctx.dp(16.0f), __kora_ctx.dp(8.0f), __kora_ctx.dp(16.0f), __kora_ctx.dp(8.0f))"));
        assert!(res.code.contains("__pool.minW[__n0] = __kora_ctx.dp(100.0f)"));
        assert!(res.code.contains("__pool.maxW[__n0] = __kora_ctx.dp(400.0f)"));
        assert!(res.code.contains("__pool.setFlag(__n0, NodePool.NF_CLIP, true)"));
        assert!(res.code.contains("__pool.setTag(__n0, \"card_1\")"));
        assert!(res.code.contains("__pool.setA11y(__n0, \"button\", \"Hero card\")"));
    }

    #[test]
    fn source_mappings_cover_state_and_widgets() {
        let src = "component M():\n    state a: i32 = 1\n    Column(gap=4):\n        Text(\"hi\")\n";
        let res = map_kora_file("m.kora", src, PluginOptions::default()).expect("ok");
        assert!(res.mappings.iter().any(|(_, sl, _)| *sl == 2));
        assert!(res.mappings.iter().any(|(_, sl, _)| *sl == 3));
        assert!(res.mappings.iter().any(|(_, sl, _)| *sl == 4));
    }

    #[test]
    fn sibling_containers_get_isolated_defer_scopes() {
        let src = r#"component Siblings():
    Column(gap=8):
        Row(gap=4):
            Text("A")
        Row(gap=4):
            Text("B")
"#;
        let res = map_kora_file("sib.kora", src, PluginOptions::default()).expect("ok");
        assert_eq!(res.code.matches("pushParent(").count(), 3);
        assert_eq!(res.code.matches("defer __kora_ctx.popParent()").count(), 3);
        assert_eq!(res.code.matches("if true:").count(), 3);
    }

    #[test]
    fn strict_tokens_false_suppresses_kora011_and_kora003_symbol_warnings() {
        let src = "component NoStrict():\n    Icon(symbol=Symbol.FAKE_ICON)\n    Surface(bg=0xFF123456):\n        Spacer(4)\n";
        let off = PluginOptions { strict_tokens: false, ..PluginOptions::default() };
        let res = map_kora_file("ns.kora", src, off).expect("ok");
        assert!(res.diagnostics.is_empty());
    }
}
