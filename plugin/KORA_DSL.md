# Kora `.kora` DSL Specification & Compiler Plugin Reference

`kora_plugin.wasm` translates declarative `.kora` single-file components into pure **retained reactive** GL-26 code targeting `kora.core` (`KoraContext`, `NodePool`, `Signal*`, `NodePool.NK_*`, `NodePool.NF_*`, `NodePool.DF_*`) with exact `source_map` line/column mappings. Zero Compose `SlotTable`, `__composer`, or `__changed` artifacts are emitted.

## Plugin Descriptor (`describe()`)

- **abi_ver**: `1`
- **name**: `"kora"`
- **version**: `"1.0.0"`
- **phases**: `["map-foreign", "frontend", "check", "lower", "pack"]`
- **attrs**: `["kora_component", "kora_state", "kora_preview", "kora_draw", "kora_measure", "kora_frame_hot", "kora_error_boundary"]`
- **file_exts**: `[".kora"]`
- **option_keys**: `["previews", "strict-tokens", "error-boundaries"]`
- **needs**: `["sdk-read", "manifest-emit", "res-emit"]`
- **provides**: `["kora-dsl", "kora-reactivity", "kora-diagnostics", "kora-previews"]`

## `.kora` Syntax

- **Indentation**: spaces only (tabs rejected).
- **Comments**: `# ...` (full line or inline outside quotes).
- **Optional headers** (top level):
  - `package kora.catalog`
  - `import kora.gfx: Symbol` (passed through verbatim; `Symbol` and `SHAPE_*` are auto-imported if referenced)
- **Optional decorators** immediately before `component`:
  - `@kora_preview` or `@kora_preview(name="Display Name")`
  - `@kora_error_boundary`
- **Component declaration**:
  - `component Name:` or `component Name(param1: Type, param2: Type = default):`
  - Emits `@kora_component` + `fn Name(...) -> i32:` returning the root `NodePool` ID.
- **State declarations** (inside component body indent):
  - `state name: i32 = expr` -> `SignalI32(expr)` + `name.bindContext(__kora_ctx)`
  - `state name: f32 = expr` -> `SignalF32(expr)` + `name.bindContext(__kora_ctx)`
  - `state name: bool = expr` -> `SignalBool(expr)` + `name.bindContext(__kora_ctx)`
  - `state name: String = expr` (alias `str`) -> `SignalStr(expr)` + `name.bindContext(__kora_ctx)`
  - `state name: Object = expr` -> `SignalObj(expr)` + `name.bindContext(__kora_ctx)`
  - Any widget property referencing a declared state identifier automatically emits `name.subscribe(__nK, (NodePool.DF_DRAW | NodePool.DF_MEASURE))`.

## Supported Widgets

| Widget | `NodePool` Kind | Container | Positional Arg #1 |
| :--- | :--- | :---: | :--- |
| `Column` | `NodePool.NK_COLUMN` | Yes | — |
| `Row` | `NodePool.NK_ROW` | Yes | — |
| `Box` | `NodePool.NK_BOX` | Yes | — |
| `Surface` | `NodePool.NK_SURFACE` | Yes | — |
| `Card` | `NodePool.NK_SURFACE` | Yes | — |
| `Button` | `NodePool.NK_SURFACE` | Yes | `label` |
| `Chip` | `NodePool.NK_SURFACE` | Yes | `label` |
| `Text` | `NodePool.NK_TEXT` | No | `text` |
| `Icon` | `NodePool.NK_ICON` | No | `symbol` |
| `Switch` | `NodePool.NK_CUSTOM` | No | `checked` |
| `Divider` | `NodePool.NK_DIVIDER` | No | — |
| `Badge` | `NodePool.NK_SURFACE` | No | `label` |
| `Spacer` | `NodePool.NK_SPACER` | No | `height` |
| `LinearWavyProgress` | `NodePool.NK_CUSTOM` | No | `progress` |
| `LoadingIndicator` | `NodePool.NK_CUSTOM` | No | — |

## Supported Properties

- Layout: `spacing=`, `padding=`, `width=`, `height=` (`-1` / `"wrap"` -> `-1.0f`, `-2` / `"fill"` / `"match"` -> `-2.0f`; numbers converted via `__kora_ctx.dp(...)`)
- Appearance: `color=`, `bg=`, `fg=`, `textColor=`, `shape=`, `corner=`, `radius=`, `elevation=`, `tonal=`, `filled=`
- Content & state: `text=`, `label=`, `style=`, `symbol=`, `checked=`, `progress=`
- Interaction: `onClick=` (sets `NodePool.NF_CLICKABLE` and calls `__pool.setClick(__nK, expr)`)

## Example (`CatalogBanner.kora`)

```kora
package kora.catalog

# Declarative MD3e catalog banner rendered via retained NodePool nodes
@kora_preview(name="Catalog Banner")
component CatalogBanner(title: String):
    state expanded: bool = false
    Surface(tonal=true, corner=24, elevation=2):
        Column(spacing=12, padding=16):
            Row(spacing=8):
                Icon(symbol=Symbol.WAND_STARS, filled=true)
                Text(title, style=headlineSmall)
                Badge("MD3e")
            Divider()
            Spacer(8)
            Button("Explore", tonal=true)
            Switch(checked=expanded.get(), label="Expressive motion")
            LinearWavyProgress(0.75f)
```

### Exact Emitted GL-26 Imports & Calls

```manda
package kora.catalog
import kora.core: KoraContext, NodePool, SignalBool
import kora.gfx: Symbol
```

Only `kora.core` symbols frozen in `CONTRACT.md` and `src/core/node_pool.manda` are emitted:
- `KoraContext.active()`, `__kora_ctx.pool`, `__kora_ctx.dp(...)`, `__kora_ctx.colors.<role>`
- `__pool.alloc(NodePool.NK_*)`, `__pool.appendChild(parent, child)`
- `__pool.setPaddingAll`, `__pool.setSize`, `__pool.setCornerAll`, `__pool.setFlag(..., NodePool.NF_*, ...)`, `__pool.setClick`, `__pool.setA11y`, `__pool.setPayload`
- `__pool.gap[id]`, `__pool.bgColor[id]`, `__pool.fgColor[id]`, `__pool.elevation[id]`, `__pool.shapeId[id]`
- `<state>.bindContext(__kora_ctx)`, `<state>.subscribe(id, (NodePool.DF_DRAW | NodePool.DF_MEASURE))`

## Static Diagnostics (`check` phase)

| Code | Level | Rule |
| :--- | :--- | :--- |
| `KORA001` | error | `@kora_draw` / `@kora_measure` calling Signal mutation (`set` / `toggle` / `setValue`). |
| `KORA002` | error | `@kora_preview` missing `@kora_component` (includes LSP quick-fix inserting `@kora_component\n`) or declaring required parameters. |
| `KORA003` | warning | Deprecated MD2 icon references (`Icons.Default`, `Icons.Filled`, `Icons.Rounded`, `Icons.Outlined`, `material-icons`) or unknown `Symbol.*` (when `strict-tokens` is enabled). |
| `KORA004` | warning | `@kora_error_boundary` when `error-boundaries = false`, plugin entrypoint components missing `@kora_error_boundary`, or API 33/34 `RuntimeShader`/`OnBackAnimationCallback` hints when `strict-tokens` is enabled. |
| `KORA005` | warning | `@kora_frame_hot` calling `Thread.sleep`, `File`, `HttpURLConnection`, `System.gc`, or `Log.d`. |
| `KORA006` | error | Non-component function calling a `@kora_component` directly (exempts `main`, `onCreate`, `init`, prefixes `build`/`render`/`mount`/`create`/`show`/`preview`/`on`/`test`/`main`/`__`, and callers accepting `ctx` / `KoraContext`). |

## Lowering (`lower`) & Packing (`pack`)

- **`frontend`**: emits `const __kora_<mod>_components: i32` and `const __kora_<mod>_previews: i32`; when `previews` is enabled and `Activity` or `KoraActivity` is imported, synthesizes launchable `class Preview_<Fn>` with `KoraContext`, `KoraHostView`, and `onDestroy` disposal.
- **`lower`**: when `error-boundaries` is enabled and `KoraContext` is in scope, wraps `@kora_error_boundary` function entry with a disposed-context guard (`if __kora_eb_ctx != null && __kora_eb_ctx.isDisposed: return ...`), and emits `const __kora_<mod>_lowered: i32` / `const __kora_<mod>_states: i32` when nonzero.
  - Note: MandaLang's `wrap_fn_body` parses `prefix` and `suffix` independently, so `try:/catch:` cannot be split across `prefix`/`suffix`; callers needing exception trapping should invoke `ErrorBoundary.runSafe(ctx, label, action)`.
- **`pack`**: when `previews` is enabled AND `Preview_<Fn>` exists in `types`, emits `values/kora_preview_<name>.kdl`, `meta-data`, and `<activity>` manifest entries. When `previews = false`, emits ZERO `res/` and ZERO manifest entries.
