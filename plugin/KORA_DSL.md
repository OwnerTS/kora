# Kora `.kora` DSL Specification & Compiler Plugin Reference (v1.1.0)

`kora_plugin.wasm` translates declarative `.kora` single-file components into pure **retained reactive** GL-26 code targeting `kora.core`, `kora.layout`, and `kora.md3e` with exact `source_map` line/column mappings and canonical nested `import:` blocks. Zero Compose `SlotTable`, `__composer`, or `__changed` artifacts are emitted.

## Plugin Descriptor (`describe()`)

- **abi_ver**: `1`
- **name**: `"kora"`
- **version**: `"1.1.0"`
- **phases**: `["map-foreign", "frontend", "check", "lower", "pack"]`
- **attrs**: `["kora_component", "kora_state", "kora_preview", "kora_draw", "kora_measure", "kora_frame_hot", "kora_error_boundary"]`
- **file_exts**: `[".kora"]`
- **option_keys**: `["previews", "preview-exported", "strict-tokens", "strict-ripples", "strict-ime", "error-boundaries", "emit-report", "emit-report-asset", "compose-parity", "minify-kora"]`
- **needs**: `["sdk-read", "manifest-emit", "res-emit", "asset-emit"]`
- **provides**: `["kora-dsl", "kora-reactivity", "kora-diagnostics", "kora-previews", "kora-reports"]`

## Consumer Configuration (`manda.kdl`)

```kdl
dep "kora/framework" path=".."

plugin "kora/framework" allow="sdk-read,manifest-emit,res-emit,asset-emit" {
    previews #true
    preview-exported #false
    strict-tokens #true
    strict-ripples #true
    strict-ime #true
    error-boundaries #true
    emit-report #true
    emit-report-asset #true
    compose-parity #true
    minify-kora #false
}
```

> Auto-sync tables: run `python tools/gen_plugin_tables.py` (or `--check`) whenever `symbol_ids.manda`, `color_scheme.manda`, or `type_scale.manda` change.

## `.kora` Syntax

- **Indentation**: spaces only (tabs rejected with diagnostic).
- **Comments**: `# ...` (ignored safely inside `"..."`, `'...'`, and `f"..."` interpolations).
- **Multiline calls/headers**: `(...)`, `[...]`, `{...}` automatically join across lines.
- **Imports**: flat user imports are merged cleanly into one canonical nested `import:` block with zero duplicates.
- **Decorators**:
  - `@kora_preview(name="...", dark=true, fontScale=1.3, seed=0xFF6750A4, widthDp=412, heightDp=915, device="phone"|"tablet"|"foldable", locale="ru")`
  - `@kora_error_boundary`
- **Component declarations**: `component Name(param: Type = default):`
  - Multi-root components wrap automatically in `KoraLayout.column(__kora_ctx, ...)` + `pushParent` + `defer __kora_ctx.popParent()`.
  - Nested containers scope `defer __kora_ctx.popParent()` via `if true:` so sibling containers never leak onto each other's stack.
- **State & Derived bindings**:
  - `state count: i32 = 0` -> `SignalI32(0)` + `count.bindContext(__kora_ctx)` (`i32`, `f32`, `bool`, `String`, `Object`)
  - `derived doubled: f32 = valSig.get() * 2.0f` -> `ComputedF32` / `ComputedI32` with auto-`invalidate()` callbacks
  - `val x = ...` / `var y = ...` local bindings
- **Reactivity**:
  - Direct bindings (`checked=expanded.get()`, `progress <=> pulseLevel`, `text=status.get()`) emit `Widget.bindSignal(__kora_ctx, id, sig)` **without** duplicate `.subscribe(...)`.
  - Reactive expressions on bindable widgets (`Text(f"Count: {count.get()}")`) emit `count.subscribeCallback(|| => { Text.setText(...) })`.
  - `references_ident` ignores string/char literals and comments while descending into `f"..."` interpolations.
- **Control flow & Events**:
  - `if` / `elif` / `else`, `for x in items:`, `when expr:` (`pat -> Widget(...)`, `else -> ...`)
  - Inline/block event lambdas: `onClick: count.set(count.get() + 1)` or indented `onClick:` block
  - Two-way bindings: `checked <=> expanded`, `value <=> sliderVal`, `progress <=> pulseLevel`
  - Custom component calls (same-file components + imported PascalCase symbols) and `slot name:` blocks
  - Theme accessors: `theme.colors.*` / `colors.*` -> `__kora_ctx.colors.*`, `theme.motion.*` -> `__kora_ctx.motionScheme.*`, `theme.type.*` -> `__kora_ctx.typeScale.*`

## Widget Registry (69 Verified Widgets)

Single declarative `WidgetDef` table in `plugin/src/dsl/registry.rs` with strict per-widget prop allowlists (no silent dropping!):

- **Layout & Motion**: `Column`, `Row`, `Box`, `Flow`, `Spacer`, `VScroll`, `HScroll`, `Overlay`, `KeyedList`, `KeyedGrid`, `Pager`, `AnimatedVisibility`, `NavTransitionHost`
- **Primitives**: `Surface`, `Text`, `RichText`, `Icon`, `Divider`, `Badge`, `BadgedBox`, `Scrim`, `DragHandle`, `VerticalDragHandle`
- **Actions** (`Button` & `Chip` are strictly leaf widgets): `Button`, `ToggleButton`, `IconButton`, `IconToggleButton`, `ButtonGroup`, `VerticalButtonGroup`, `SplitButton`, `Fab`, `ExtendedFab`, `FabMenu`
- **Selection**: `Checkbox`, `RadioButton`, `Switch`, `Chip`, `Slider`, `CenteredSlider`, `VerticalSlider`, `RangeSlider`, `SingleChoiceSegmentedButtonRow`, `MultiChoiceSegmentedButtonRow`
- **Inputs**: `TextField`, `OutlinedTextField`, `SecureTextField`, `ScrollField`
- **Indicators**: `LoadingIndicator`, `ContainedLoadingIndicator`, `LinearWavyProgress`, `CircularWavyProgress`, `LinearProgressIndicator`, `CircularProgressIndicator`
- **Containers**: `Card`, `ListItem`, `SegmentedListItem`, `Carousel`, `PullToRefresh`, `SwipeToDismissBox`
- **Navigation**: `NavigationBar`, `ShortNavigationBar`, `FloatingNavigationBar`, `NavigationRail`, `WideNavigationRail`, `TabRow`, `FloatingToolbar`, `DockedToolbar`, `AppBar`, `SearchBar`
- **Overlays & Extras**: `ModalBottomSheet`, `AlertDialog`, `SnackbarHost`, `Menu`, `ExposedDropdownMenu`, `Tooltip`, `DatePicker`, `TimePicker`, `InteractiveScrollbar`, `Scaffold`, `Label`

## Diagnostics (`KORA001`–`KORA012`)

| Code | Level | Rule |
| :--- | :--- | :--- |
| `KORA001` | error | `@kora_draw` / `@kora_measure` calling Signal mutation (ignores `Paint.set`, `RectF.set`, `HashMap.set`, etc.). |
| `KORA002` | error | `@kora_preview` missing `@kora_component` or declaring required params (quick-fix inserts `@kora_component` or wrapper). |
| `KORA003` | warning/error | Unknown `Symbol.*` / MD2 icon refs / unknown enum (`role`, `style`, `align`, `size`, `variant`, `shape`) / widget & prop typos with Levenshtein fuzzy LSP quick-fixes. |
| `KORA004` | warning | Missing `@kora_error_boundary` on entrypoints or unguarded API 33/34 APIs (deduplicated; respects `if api >= 33/34:` guards). |
| `KORA005` | warning | `@kora_frame_hot` calling blocking/heavy helpers (`Thread.sleep`, `File`, `OkHttpClient`, `saveLayer`, `BitmapFactory.decode*`, `System.gc`, `Log.*`, `join`). |
| `KORA006` | error | Non-component calling `@kora_component` directly (tight CamelCase exemptions; quick-fix inserts `@kora_component`). |
| `KORA007` | warning | 120Hz alloc/churn (`Paint`, `Path`, `RectF`, `Matrix`, `Shader`, `StringBuilder`, `DecimalFormat`, `split`, `toLowerCase`). |
| `KORA008` | warning | Ripple overuse (`strict-ripples`): `ripple=true` on static containers, nested ripples, high `RippleState` density. |
| `KORA009` | warning | IME/focus lint (`strict-ime`): `showSoftInput` without `requestFocus`, `SHOW_IMPLICIT`, `clearFocus()` in layout/draw/sync, `FLAG_NOT_FOCUSABLE`. |
| `KORA010` | warning | Unbalanced `pushParent` / `beginMount` without `defer popParent()` / `endMount()` (quick-fix inserts `defer`). |
| `KORA011` | warning | Hardcoded `0xAARRGGBB` color literals outside token files under `strict-tokens` (with nearest-token suggestion/quick-fix). |
| `KORA012` | warning | Deprecated Android APIs under targetSdk 36 (`setStatusBarColor`, `setNavigationBarColor`, `*ContrastEnforced`, `getDefaultDisplay`, `setSystemUiVisibility`). |

## Lowering (`lower`) & Packing (`pack`)

- **`frontend`**: rich `@kora_preview` Activities wrapped with `ErrorBoundary.runSafe` (or `try/catch`); zero deprecated status/nav bar calls; supports static methods on `object`/`class`.
- **`lower`**: type-safe `@kora_error_boundary` disposal guards (`void->return`, `bool->return false`, `f32->return 0.0f`, `f64->return 0.0`, `i64->return 0`, `i32->return -1`, refs->`return null`); debug metadata gated by `compose-parity && !minify-kora`.
- **`pack`**: preview `<activity>` defaults to `exported=#false` (opt-in `preview-exported #true`); `values/kora_report_*.kdl` & `meta-data` gated by `emit-report && !minify-kora`; `assets/kora_build_report_*.kdl` gated by `emit-report-asset && !minify-kora`.
