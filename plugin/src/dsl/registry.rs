//! Single source-of-truth declarative registry of Kora MD3e & Layout widgets.
//!
//! Replaces duplicated matches across parsing, prop validation, import scanning, and codegen.
//! Every factory listed here is verified against `src/md3e/*.manda` and `src/layout/*.manda`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    Str,
    Bool,
    F32,
    I32,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct BindSignalSpec {
    pub method: &'static str,
    pub prop_key: &'static str,
    pub setter: &'static str,
    pub kind: SignalKind,
}

#[derive(Clone, Copy, Debug)]
pub struct WidgetDef {
    pub name: &'static str,
    pub node_kind: &'static str,
    pub is_container: bool,
    pub positional_prop: Option<&'static str>,
    pub bind_signal: Option<BindSignalSpec>,
    pub md3e_imports: &'static [&'static str],
    pub uses_layout: bool,
    pub uses_animated: bool,
    pub uses_keyed: &'static str,
    pub allowed_props: &'static [&'static str],
    pub supports_ripple_prop: bool,
}

const LAYOUT_PROPS: &[&str] = &[
    "spacing", "gap", "hGap", "vGap", "padding", "padL", "padT", "padR", "padB", "padH", "padV",
    "width", "height", "minW", "minH", "maxW", "maxH", "weight", "align", "mainAlign", "crossAlign",
    "bg", "color", "role", "bgRole", "corner", "radius", "elevation", "border", "borderColor",
    "strokeWidth", "alpha", "visible", "clip", "onClick", "onLongClick", "testTag", "a11yLabel",
    "a11yRole", "ripple", "animation", "transition",
];

const SURFACE_PROPS: &[&str] = &[
    "role", "bgRole", "bg", "color", "tonal", "corner", "radius", "elevation", "elevated",
    "border", "borderColor", "strokeWidth", "strokeRole", "padding", "padL", "padT", "padR", "padB",
    "padH", "padV", "width", "height", "minW", "minH", "maxW", "maxH", "weight", "alpha", "visible",
    "clip", "ripple", "onClick", "onLongClick", "testTag", "a11yLabel", "a11yRole",
];

const CARD_PROPS: &[&str] = &[
    "variant", "elevated", "padding", "padL", "padT", "padR", "padB", "padH", "padV",
    "corner", "radius", "spacing", "gap", "width", "height", "minW", "minH", "maxW", "maxH",
    "weight", "alpha", "visible", "clip", "morphOnPress", "ripple", "onClick", "onLongClick",
    "testTag", "a11yLabel", "a11yRole",
];

const TEXT_PROPS: &[&str] = &[
    "text", "label", "style", "role", "fg", "textColor", "color", "align", "maxLines",
    "padding", "padL", "padT", "padR", "padB", "padH", "padV", "width", "height", "minW", "maxW",
    "weight", "alpha", "visible", "onClick", "onLongClick", "testTag", "a11yLabel", "a11yRole",
];

const RICH_TEXT_PROPS: &[&str] = &[
    "builder", "spanned", "style", "role", "fg", "textColor", "color", "maxLines", "lineSpacing",
    "width", "height", "weight", "alpha", "visible", "testTag", "a11yLabel",
];

const ICON_PROPS: &[&str] = &[
    "symbol", "icon", "size", "width", "height", "filled", "role", "fg", "textColor", "color",
    "weight", "alpha", "visible", "a11yLabel", "testTag", "onClick",
];

const BUTTON_PROPS: &[&str] = &[
    "label", "text", "variant", "tonal", "size", "symbol", "icon", "trailingSymbol", "shape",
    "enabled", "width", "height", "weight", "alpha", "visible", "ripple", "onClick", "onLongClick",
    "testTag", "a11yLabel", "a11yRole",
];

const TOGGLE_BUTTON_PROPS: &[&str] = &[
    "label", "text", "checked", "variant", "tonal", "size", "symbol", "icon", "checkedSymbol",
    "shape", "enabled", "width", "height", "weight", "alpha", "visible", "ripple", "onToggle",
    "onClick", "testTag", "a11yLabel",
];

const ICON_BUTTON_PROPS: &[&str] = &[
    "symbol", "icon", "variant", "size", "widthVariant", "filled", "enabled", "checked",
    "checkedSymbol", "alpha", "visible", "ripple", "onClick", "onToggle", "a11yLabel", "testTag",
];

const BUTTON_GROUP_PROPS: &[&str] = &[
    "size", "gap", "spacing", "variant", "singleSelect", "width", "height", "weight", "alpha",
    "visible", "testTag",
];

const SPLIT_BUTTON_PROPS: &[&str] = &[
    "label", "text", "variant", "size", "symbol", "icon", "expanded", "enabled", "onClick",
    "onLeadingClick", "onTrailingClick", "alpha", "visible", "testTag",
];

const FAB_PROPS: &[&str] = &[
    "symbol", "icon", "label", "text", "size", "role", "expanded", "onClick", "a11yLabel",
    "alpha", "visible", "testTag",
];

const CHECKBOX_PROPS: &[&str] = &[
    "checked", "state", "label", "text", "enabled", "onToggle", "onClick", "width", "weight",
    "alpha", "visible", "testTag", "a11yLabel",
];

const RADIO_PROPS: &[&str] = &[
    "selected", "checked", "label", "text", "enabled", "onSelect", "onClick", "width", "weight",
    "alpha", "visible", "testTag", "a11yLabel",
];

const SWITCH_PROPS: &[&str] = &[
    "checked", "label", "text", "withIcons", "enabled", "onToggle", "onClick", "width", "weight",
    "alpha", "visible", "testTag", "a11yLabel",
];

const CHIP_PROPS: &[&str] = &[
    "label", "text", "variant", "symbol", "icon", "selected", "filled", "tonal", "elevated",
    "initials", "enabled", "onClick", "onToggle", "onClose", "alpha", "visible", "ripple",
    "testTag", "a11yLabel",
];

const SLIDER_PROPS: &[&str] = &[
    "value", "min", "max", "steps", "centerFraction", "showBubble", "enabled", "onChange",
    "width", "height", "weight", "alpha", "visible", "testTag", "a11yLabel",
];

const RANGE_SLIDER_PROPS: &[&str] = &[
    "start", "end", "min", "max", "showBubble", "enabled", "onChange", "width", "weight",
    "alpha", "visible", "testTag", "a11yLabel",
];

const SEGMENTED_ROW_PROPS: &[&str] = &[
    "labels", "items", "selected", "checked", "icons", "onSelect", "onToggle", "width", "weight",
    "alpha", "visible", "testTag",
];

const TEXT_FIELD_PROPS: &[&str] = &[
    "state", "value", "text", "label", "placeholder", "supporting", "symbol", "icon", "outlined",
    "tonal", "corner", "width", "weight", "alpha", "visible", "onChange", "onSubmit", "error",
    "isError", "maxLines", "singleLine", "testTag", "a11yLabel",
];

const SCROLL_FIELD_PROPS: &[&str] = &[
    "state", "label", "unit", "width", "weight", "alpha", "visible", "testTag",
];

const PROGRESS_PROPS: &[&str] = &[
    "progress", "value", "thick", "size", "strokeWidth", "height", "width", "role", "trackRole",
    "color", "fg", "gap", "showStopIndicator", "showTrack", "weight", "alpha", "visible", "testTag",
];

const DIVIDER_PROPS: &[&str] = &[
    "orientation", "thickness", "insetStart", "insetEnd", "role", "bg", "color", "width", "height",
    "alpha", "visible", "testTag",
];

const BADGE_PROPS: &[&str] = &[
    "label", "text", "count", "maxValue", "size", "role", "bg", "color", "tonal", "alpha",
    "visible", "testTag", "a11yLabel",
];

const BADGED_BOX_PROPS: &[&str] = &[
    "anchor", "badge", "offsetX", "offsetY", "width", "height", "alpha", "visible", "testTag",
];

const SCRIM_PROPS: &[&str] = &[
    "alpha", "visible", "color", "bg", "onClick", "onDismiss", "width", "height", "testTag",
];

const HANDLE_PROPS: &[&str] = &[
    "width", "height", "vPad", "hPad", "role", "color", "alpha", "visible", "testTag",
];

const SPACER_PROPS: &[&str] = &["width", "height", "size", "weight"];

const LIST_ITEM_PROPS: &[&str] = &[
    "headline", "title", "text", "supporting", "overline", "symbol", "icon", "trailingSymbol",
    "trailingText", "avatarText", "selected", "enabled", "index", "count", "showDragHandle",
    "onClick", "width", "weight", "alpha", "visible", "testTag", "a11yLabel",
];

const CAROUSEL_PROPS: &[&str] = &[
    "state", "height", "itemWidth", "gap", "spacing", "corner", "showDots", "padding", "variant",
    "width", "weight", "alpha", "visible", "testTag",
];

const PULL_REFRESH_PROPS: &[&str] = &[
    "state", "threshold", "maxPull", "indicatorSize", "width", "height", "weight", "alpha", "visible",
];

const SWIPE_DISMISS_PROPS: &[&str] = &[
    "state", "startIcon", "endIcon", "startLabel", "endLabel", "corner", "threshold", "width",
    "height", "weight", "alpha", "visible",
];

const ANIMATED_VIS_PROPS: &[&str] = &[
    "visible", "mode", "transition", "animation", "width", "height", "weight", "alpha", "testTag",
];

const NAV_PROPS: &[&str] = &[
    "items", "tabs", "actions", "selected", "horizontal", "expanded", "vibrant", "vertical",
    "symbol", "icon", "fabIcon", "fabLabel", "fabPosition", "variant", "onSelect", "onAction",
    "onFabClick", "width", "height", "weight", "alpha", "visible", "testTag",
];

const APP_BAR_PROPS: &[&str] = &[
    "title", "text", "subtitle", "variant", "navIcon", "symbol", "actionIcons", "onNavClick",
    "onAction", "width", "alpha", "visible", "testTag",
];

const SEARCH_BAR_PROPS: &[&str] = &[
    "hint", "placeholder", "symbol", "icon", "suggestions", "onChange", "onQuery", "onClick",
    "width", "alpha", "visible", "testTag",
];

const SHEET_PROPS: &[&str] = &[
    "body", "content", "partialFraction", "expandedFraction", "peekHeight", "onDismiss",
    "alpha", "visible", "testTag",
];

const DIALOG_PROPS: &[&str] = &[
    "title", "text", "body", "confirmLabel", "dismissLabel", "symbol", "icon", "onConfirm",
    "onDismiss", "padding", "visible", "testTag",
];

const SNACKBAR_PROPS: &[&str] = &["width", "height", "visible", "testTag"];

const MENU_PROPS: &[&str] = &[
    "items", "options", "label", "variant", "expanded", "selected", "onSelect", "width", "visible",
    "testTag",
];

const TOOLTIP_PROPS: &[&str] = &[
    "text", "title", "body", "actionLabel", "onAction", "visible", "showCaret", "testTag",
];

const PICKER_PROPS: &[&str] = &[
    "mode", "hour", "minute", "is24Hour", "embedded", "range", "onChange", "onSelect", "visible",
    "testTag",
];

const SCROLLBAR_PROPS: &[&str] = &[
    "orientation", "fade", "thickness", "color", "onDrag", "width", "height", "visible",
];

const SCAFFOLD_PROPS: &[&str] = &[
    "topBar", "bottomBar", "fab", "fabPosition", "snackbarHost", "content", "role", "autoPadding",
    "width", "height", "visible",
];

const LABEL_PROPS: &[&str] = &["content", "text", "label", "persistent", "position", "visible"];

const KEYED_LIST_PROPS: &[&str] = &["adapter", "gap", "spacing", "padding", "width", "height", "weight", "visible"];
const KEYED_GRID_PROPS: &[&str] = &["adapter", "columns", "hGap", "vGap", "gap", "padding", "width", "height", "weight", "visible"];
const PAGER_PROPS: &[&str] = &["adapter", "horizontal", "looping", "snap", "width", "height", "weight", "visible"];
const SCROLL_PROPS: &[&str] = &["padding", "width", "height", "weight", "alpha", "visible", "clip", "testTag"];

/// Complete declarative table of 69 verified Kora widgets.
pub const WIDGET_DEFS: &[WidgetDef] = &[
    // --- Layout & Motion ---
    WidgetDef { name: "Column", node_kind: "NodePool.NK_COLUMN", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: LAYOUT_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "Row", node_kind: "NodePool.NK_ROW", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: LAYOUT_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "Box", node_kind: "NodePool.NK_BOX", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: LAYOUT_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "Flow", node_kind: "NodePool.NK_FLOW", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: LAYOUT_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Spacer", node_kind: "NodePool.NK_SPACER", is_container: false, positional_prop: Some("height"), bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: SPACER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "VScroll", node_kind: "NodePool.NK_SCROLL", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: SCROLL_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "HScroll", node_kind: "NodePool.NK_SCROLL", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: SCROLL_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Overlay", node_kind: "NodePool.NK_OVERLAY", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: true, uses_animated: false, uses_keyed: "", allowed_props: LAYOUT_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "KeyedList", node_kind: "NodePool.NK_LIST", is_container: false, positional_prop: Some("adapter"), bind_signal: None, md3e_imports: &[], uses_layout: false, uses_animated: false, uses_keyed: "KeyedList", allowed_props: KEYED_LIST_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "KeyedGrid", node_kind: "NodePool.NK_GRID", is_container: false, positional_prop: Some("adapter"), bind_signal: None, md3e_imports: &[], uses_layout: false, uses_animated: false, uses_keyed: "KeyedGrid", allowed_props: KEYED_GRID_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Pager", node_kind: "NodePool.NK_PAGER", is_container: false, positional_prop: Some("adapter"), bind_signal: None, md3e_imports: &[], uses_layout: false, uses_animated: false, uses_keyed: "KoraPager", allowed_props: PAGER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "AnimatedVisibility", node_kind: "NodePool.NK_BOX", is_container: true, positional_prop: Some("visible"), bind_signal: None, md3e_imports: &[], uses_layout: false, uses_animated: true, uses_keyed: "", allowed_props: ANIMATED_VIS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "NavTransitionHost", node_kind: "NodePool.NK_OVERLAY", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &[], uses_layout: false, uses_animated: true, uses_keyed: "", allowed_props: SCROLL_PROPS, supports_ripple_prop: false },

    // --- Primitives ---
    WidgetDef { name: "Surface", node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &["Surface", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SURFACE_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "Text", node_kind: "NodePool.NK_TEXT", is_container: false, positional_prop: Some("text"), bind_signal: Some(BindSignalSpec { method: "Text.bindSignal", prop_key: "text", setter: "Text.setText", kind: SignalKind::Str }), md3e_imports: &["Text", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TEXT_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "RichText", node_kind: "NodePool.NK_TEXT", is_container: false, positional_prop: Some("builder"), bind_signal: None, md3e_imports: &["RichText", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: RICH_TEXT_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Icon", node_kind: "NodePool.NK_ICON", is_container: false, positional_prop: Some("symbol"), bind_signal: None, md3e_imports: &["Icon", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: ICON_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Divider", node_kind: "NodePool.NK_DIVIDER", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["Divider", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: DIVIDER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Badge", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["Badge", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: BADGE_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "BadgedBox", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["BadgedBox"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: BADGED_BOX_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Scrim", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("alpha"), bind_signal: None, md3e_imports: &["Scrim"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SCRIM_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "DragHandle", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["DragHandle", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: HANDLE_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "VerticalDragHandle", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["VerticalDragHandle", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: HANDLE_PROPS, supports_ripple_prop: false },

    // --- Actions (Button & Chip are strictly LEAF widgets per ButtonDelegate/ChipDelegate!) ---
    WidgetDef { name: "Button", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["Button", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: BUTTON_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "ToggleButton", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: Some(BindSignalSpec { method: "ToggleButton.bindSignal", prop_key: "checked", setter: "ToggleButton.setChecked", kind: SignalKind::Bool }), md3e_imports: &["ToggleButton", "Button", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TOGGLE_BUTTON_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "IconButton", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("symbol"), bind_signal: None, md3e_imports: &["IconButton", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: ICON_BUTTON_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "IconToggleButton", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("symbol"), bind_signal: None, md3e_imports: &["IconToggleButton", "IconButton", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: ICON_BUTTON_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "ButtonGroup", node_kind: "NodePool.NK_ROW", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &["ButtonGroup", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: BUTTON_GROUP_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "VerticalButtonGroup", node_kind: "NodePool.NK_COLUMN", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &["VerticalButtonGroup", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: BUTTON_GROUP_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SplitButton", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["SplitButton", "Button", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SPLIT_BUTTON_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Fab", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("symbol"), bind_signal: None, md3e_imports: &["Fab", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: FAB_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "ExtendedFab", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["ExtendedFab", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: FAB_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "FabMenu", node_kind: "NodePool.NK_CUSTOM", is_container: true, positional_prop: Some("expanded"), bind_signal: None, md3e_imports: &["FabMenu"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: FAB_PROPS, supports_ripple_prop: false },

    // --- Selection ---
    WidgetDef { name: "Checkbox", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("checked"), bind_signal: Some(BindSignalSpec { method: "Checkbox.bindSignal", prop_key: "checked", setter: "Checkbox.setState", kind: SignalKind::Bool }), md3e_imports: &["Checkbox"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: CHECKBOX_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "RadioButton", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("selected"), bind_signal: None, md3e_imports: &["RadioButton"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: RADIO_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Switch", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("checked"), bind_signal: Some(BindSignalSpec { method: "Switch.bindSignal", prop_key: "checked", setter: "Switch.setChecked", kind: SignalKind::Bool }), md3e_imports: &["Switch"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SWITCH_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Chip", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["Chip"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: CHIP_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "Slider", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: Some(BindSignalSpec { method: "Slider.bindSignal", prop_key: "value", setter: "Slider.setValue", kind: SignalKind::F32 }), md3e_imports: &["Slider"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SLIDER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "CenteredSlider", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: Some(BindSignalSpec { method: "CenteredSlider.bindSignal", prop_key: "value", setter: "CenteredSlider.setValue", kind: SignalKind::F32 }), md3e_imports: &["CenteredSlider"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SLIDER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "VerticalSlider", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: Some(BindSignalSpec { method: "VerticalSlider.bindSignal", prop_key: "value", setter: "VerticalSlider.setValue", kind: SignalKind::F32 }), md3e_imports: &["VerticalSlider"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SLIDER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "RangeSlider", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["RangeSlider"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: RANGE_SLIDER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SingleChoiceSegmentedButtonRow", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("labels"), bind_signal: Some(BindSignalSpec { method: "SingleChoiceSegmentedButtonRow.bindSignal", prop_key: "selected", setter: "SingleChoiceSegmentedButtonRow.setSelected", kind: SignalKind::I32 }), md3e_imports: &["SingleChoiceSegmentedButtonRow"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SEGMENTED_ROW_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "MultiChoiceSegmentedButtonRow", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("labels"), bind_signal: None, md3e_imports: &["MultiChoiceSegmentedButtonRow"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SEGMENTED_ROW_PROPS, supports_ripple_prop: false },

    // --- Inputs ---
    WidgetDef { name: "TextField", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: None, md3e_imports: &["TextField"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TEXT_FIELD_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "OutlinedTextField", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: None, md3e_imports: &["OutlinedTextField"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TEXT_FIELD_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SecureTextField", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("value"), bind_signal: None, md3e_imports: &["SecureTextField"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TEXT_FIELD_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "ScrollField", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("state"), bind_signal: None, md3e_imports: &["ScrollField"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SCROLL_FIELD_PROPS, supports_ripple_prop: false },

    // --- Indicators ---
    WidgetDef { name: "LoadingIndicator", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: None, md3e_imports: &["LoadingIndicator", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "ContainedLoadingIndicator", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: None, md3e_imports: &["ContainedLoadingIndicator", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "LinearWavyProgress", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: Some(BindSignalSpec { method: "LinearWavyProgress.bindSignal", prop_key: "progress", setter: "LinearWavyProgress.setProgress", kind: SignalKind::F32 }), md3e_imports: &["LinearWavyProgress", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "CircularWavyProgress", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: Some(BindSignalSpec { method: "CircularWavyProgress.bindSignal", prop_key: "progress", setter: "CircularWavyProgress.setProgress", kind: SignalKind::F32 }), md3e_imports: &["CircularWavyProgress", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "LinearProgressIndicator", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: Some(BindSignalSpec { method: "LinearProgressIndicator.bindSignal", prop_key: "progress", setter: "LinearProgressIndicator.setProgress", kind: SignalKind::F32 }), md3e_imports: &["LinearProgressIndicator", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "CircularProgressIndicator", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("progress"), bind_signal: Some(BindSignalSpec { method: "CircularProgressIndicator.bindSignal", prop_key: "progress", setter: "CircularProgressIndicator.setProgress", kind: SignalKind::F32 }), md3e_imports: &["CircularProgressIndicator", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PROGRESS_PROPS, supports_ripple_prop: false },

    // --- Containers ---
    WidgetDef { name: "Card", node_kind: "NodePool.NK_SURFACE", is_container: true, positional_prop: None, bind_signal: None, md3e_imports: &["Card"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: CARD_PROPS, supports_ripple_prop: true },
    WidgetDef { name: "ListItem", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("headline"), bind_signal: None, md3e_imports: &["ListItem"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: LIST_ITEM_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SegmentedListItem", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("headline"), bind_signal: None, md3e_imports: &["SegmentedListItem"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: LIST_ITEM_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Carousel", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("state"), bind_signal: None, md3e_imports: &["Carousel"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: CAROUSEL_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "PullToRefresh", node_kind: "NodePool.NK_CUSTOM", is_container: true, positional_prop: Some("state"), bind_signal: None, md3e_imports: &["PullToRefresh"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PULL_REFRESH_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SwipeToDismissBox", node_kind: "NodePool.NK_CUSTOM", is_container: true, positional_prop: Some("state"), bind_signal: None, md3e_imports: &["SwipeToDismissBox"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SWIPE_DISMISS_PROPS, supports_ripple_prop: false },

    // --- Navigation ---
    WidgetDef { name: "NavigationBar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: None, md3e_imports: &["NavigationBar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "ShortNavigationBar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: None, md3e_imports: &["ShortNavigationBar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "FloatingNavigationBar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: Some(BindSignalSpec { method: "FloatingNavigationBar.bindSignal", prop_key: "selected", setter: "FloatingNavigationBar.setSelected", kind: SignalKind::I32 }), md3e_imports: &["FloatingNavigationBar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "NavigationRail", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: None, md3e_imports: &["NavigationRail"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "WideNavigationRail", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: None, md3e_imports: &["WideNavigationRail"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "TabRow", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("tabs"), bind_signal: None, md3e_imports: &["TabRow"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "FloatingToolbar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("actions"), bind_signal: None, md3e_imports: &["FloatingToolbar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "DockedToolbar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("actions"), bind_signal: None, md3e_imports: &["DockedToolbar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: NAV_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "AppBar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("title"), bind_signal: None, md3e_imports: &["AppBar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: APP_BAR_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SearchBar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("hint"), bind_signal: None, md3e_imports: &["SearchBar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SEARCH_BAR_PROPS, supports_ripple_prop: false },

    // --- Overlays & Extras ---
    WidgetDef { name: "ModalBottomSheet", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("body"), bind_signal: None, md3e_imports: &["ModalBottomSheet"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SHEET_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "AlertDialog", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("title"), bind_signal: None, md3e_imports: &["AlertDialog"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: DIALOG_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "SnackbarHost", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["SnackbarHost"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SNACKBAR_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Menu", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("items"), bind_signal: None, md3e_imports: &["KoraMenu"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: MENU_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "ExposedDropdownMenu", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("label"), bind_signal: None, md3e_imports: &["ExposedDropdownMenu"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: MENU_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Tooltip", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("text"), bind_signal: None, md3e_imports: &["Tooltip"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: TOOLTIP_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "DatePicker", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["DatePicker"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PICKER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "TimePicker", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["TimePicker"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: PICKER_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "InteractiveScrollbar", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["InteractiveScrollbar"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SCROLLBAR_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Scaffold", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: None, bind_signal: None, md3e_imports: &["Scaffold", "Md3eStyle"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: SCAFFOLD_PROPS, supports_ripple_prop: false },
    WidgetDef { name: "Label", node_kind: "NodePool.NK_CUSTOM", is_container: false, positional_prop: Some("text"), bind_signal: None, md3e_imports: &["Label"], uses_layout: false, uses_animated: false, uses_keyed: "", allowed_props: LABEL_PROPS, supports_ripple_prop: false },
];

pub const ALIGN_VALUES: &[&str] = &[
    "start",
    "center",
    "end",
    "stretch",
    "spaceBetween",
    "spaceAround",
    "spaceEvenly",
];

pub const SIZE_VALUES: &[&str] = &["xs", "s", "m", "l", "xl", "XS", "S", "M", "L", "XL"];
pub const BUTTON_VARIANTS: &[&str] = &["filled", "tonal", "elevated", "outlined", "text"];
pub const ICON_BUTTON_VARIANTS: &[&str] = &["standard", "filled", "tonal", "outlined"];
pub const CARD_VARIANTS: &[&str] = &["filled", "elevated", "outlined"];
pub const CHIP_VARIANTS: &[&str] = &[
    "assist",
    "filter",
    "input",
    "suggestion",
    "people",
    "elevatedAssist",
    "elevatedFilter",
    "elevatedSuggestion",
    "tonalFilter",
    "tonalInput",
];
pub const SHAPE_VALUES: &[&str] = &["round", "square"];
pub const EVENT_HANDLER_KEYS: &[&str] = &[
    "onClick",
    "onLongClick",
    "onChange",
    "onToggle",
    "onSelect",
    "onSubmit",
    "onDismiss",
    "onClose",
    "onAction",
    "onFabClick",
    "onNavClick",
    "onQuery",
    "onConfirm",
    "onLeadingClick",
    "onTrailingClick",
    "onDrag",
];

pub fn lookup_widget(name: &str) -> Option<&'static WidgetDef> {
    WIDGET_DEFS.iter().find(|w| w.name == name)
}

pub fn all_widget_names() -> Vec<&'static str> {
    WIDGET_DEFS.iter().map(|w| w.name).collect()
}

pub fn is_event_key(key: &str) -> bool {
    EVENT_HANDLER_KEYS.contains(&key)
}

pub fn map_align(align: &str) -> Option<&'static str> {
    match align.trim() {
        "start" => Some("NodePool.AL_START"),
        "center" => Some("NodePool.AL_CENTER"),
        "end" => Some("NodePool.AL_END"),
        "stretch" => Some("NodePool.AL_STRETCH"),
        "spaceBetween" => Some("NodePool.AL_SPACE_BETWEEN"),
        "spaceAround" => Some("NodePool.AL_SPACE_AROUND"),
        "spaceEvenly" => Some("NodePool.AL_SPACE_EVENLY"),
        _ => None,
    }
}

pub fn map_size(sz: &str) -> Option<&'static str> {
    match sz.trim() {
        "xs" | "XS" => Some("Md3eStyle.SIZE_XS"),
        "s" | "S" => Some("Md3eStyle.SIZE_S"),
        "m" | "M" => Some("Md3eStyle.SIZE_M"),
        "l" | "L" => Some("Md3eStyle.SIZE_L"),
        "xl" | "XL" => Some("Md3eStyle.SIZE_XL"),
        _ => None,
    }
}
