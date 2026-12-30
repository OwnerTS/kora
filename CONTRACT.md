# Kora Framework — Canonical Cross-Module Contract (GL-26 / GT-26, Android 12+ / API 31+)

ALL modules follow these exact package names, class names, method signatures, and GL-26/GT-26 rules for **`manda 27d2b4`**.

## 0. Hard GL-26 / GT-26 Rules (`manda 27d2b4`)
- Canonical style: `val` / `var`, `fn` (sync default), `#` comments, `when ... -> ... else ->`, `&&` / `||` / `!`, `expr?`, `expr orelse fallback`, `null` / `void`.
- NO `/* */` block comments, NO `"""` multiline strings, NO `0o`, NO `++`/`--`, NO `if` as expression (use `cond ? a : b`).
- NO invalid char escapes such as `'\f'` (use integer literal `12` / `0x0C`).
- NO `$` in user identifiers!
- **ALWAYS parenthesize bitwise operations** when mixing with arithmetic/comparisons: `((a & 0xFF) == 0)`, `((x << 8) | y)`.
- **Linear Android resources**: `manda 27d2b4` infers `VelocityTracker` and `MotionEvent.obtain` as linear resources (`E0380`/`E0388`); recycle unconditionally on every path (or via `defer`).
- **NO erased DEX overload collisions**: e.g., `NodeId` erases to `I` (same as `i32`, `enum`), `Dp`/`Sp`/`ColorArgb` erase to `F`/`I`, 2-field packed `value struct`s erase to `J` (same as `i64`). Give distinct method names when overloads differ only by wrapper/enum/primitive!
- **Imports**: Every non-`std` import MUST be used (otherwise `manda check` fails). Avoid duplicate leaf names without `as`.
- **No Kotlin/AndroidX/Compose/Coroutines/SlotTable/Modifier.Node/MD2 Icons!**
- **API 31+ baseline** (`minSdk = 31`, `targetSdk = 36`). Always guard API 33+ (`RuntimeShader`, `OnBackInvokedCallback`), API 34+ (`OnBackAnimationCallback`, Chroma6) with `if api >= 33:` / `if api >= 34:`.
- **Cross-file constants**: Top-level `const` is NOT exported across files in a `package`. Always use `static const` inside `class`/`object` (`NodePool.NK_BOX`, `NodePool.DF_MEASURE`, `NodePool.NF_VISIBLE`, `NodePool.AL_CENTER`, `BoundsConst.INF`, `MaterialShapesLib.SHAPE_CIRCLE`, `Symbol.HOME`, `ButtonTokenVals.*`).
- **NodeDelegate / NodePool**: Reference `NodePool.NK_*`, `NodePool.DF_*`, `NodePool.NF_*`, `NodePool.AL_*`, `NodePool.A11Y_ROLE_*`.
- **Icons**: ONLY `kora.gfx.Symbol.*` (212 real Material Symbols Rounded; check `src/gfx/symbol_ids.manda` for exact names — e.g., `Symbol.WAND_STARS`, `Symbol.STARS`, `Symbol.KEYBOARD_ARROW_DOWN`, `Symbol.LIGHT_MODE`, `Symbol.DARK_MODE`, NOT legacy `AUTO_AWESOME`/`EXPAND_MORE`).
- **Binary assets**: `shapes.bin` & `icons.bin` are zlib-9 + Base64 packed inside `src/gfx/packed_assets.manda` (loaded cleanly at runtime — do NOT use `comptime embedBytes` on large assets).
- **GT-26 packaging & profiles**: Use `--release`, `--profile release-small`, custom `embed`/`usb-fast` profiles in `manda.kdl`, `manda verify <apk> [--v4-sig <apk>.idsig]`, and `manda aab`. Legacy flags `--shrink`/`--minify`/`--opt-size`/`--mapping` are removed in `manda 27d2b4`.

## 1. Exact Packages & Directory Layout (`src/`, 60 `.manda` files)

| Package | Directory | Key Files |
| :--- | :--- | :--- |
| `kora.tokens` | `src/tokens/` | `units`, `color_scheme`, `hct`, `dynamic_color`, `type_scale`, `generated_tokens` |
| `kora.core` | `src/core/` | `bounds`, `node_pool`, `signals`, `context`, `frame_clock`, `host_view`, `gestures`, `error_boundary`, `a11y`, `haptics` |
| `kora.motion` | `src/motion/` | `spring_bank`, `easing`, `motion_scheme`, `decay`, `nav_transitions`, `transitions` |
| `kora.gfx` | `src/gfx/` | `packed_assets`, `shapes`, `polygon_builder`, `morph`, `corner_morph`, `icons`, `symbol_ids`, `ripple`, `effects`, `fonts` |
| `kora.text` | `src/text/` | `span_style`, `rich_text`, `bullet_span`, `annotations`, `layout_cache` |
| `kora.layout` | `src/layout/` | `flex`, `flow`, `scroll`, `pager`, `keyed_list`, `keyed_grid`, `animated`, `insets` |
| `kora.adaptive` | `src/adaptive/` | `window_size_class`, `adaptive_info`, `navigation_suite`, `pane_scaffolds` |
| `kora.host` | `src/host/` | `standalone`, `extera_adapter` |
| `kora.md3e` | `src/md3e/` | `primitives`, `actions`, `selection`, `indicators`, `inputs`, `containers`, `navigation`, `overlays`, `extras` |

## 2. Core Primitive Types & Value Structs

### `package kora.tokens`
- `src/tokens/units.manda`:
  - `value struct Dp: value: f32` (`static fn of(v: f32) -> Dp`, `inline fn px(density: f32) -> f32`)
  - `value struct Sp: value: f32` (`static fn of(v: f32) -> Sp`, `inline fn px(density: f32, fontScale: f32) -> f32`)
  - `value struct ColorArgb: argb: i32` (`static fn of(v: i32) -> ColorArgb`, `static fn rgb(r: i32, g: i32, b: i32) -> ColorArgb`, `static fn argb(a: i32, r: i32, g: i32, b: i32) -> ColorArgb`, `static fn withAlpha(color: i32, alpha: f32) -> i32`, `static fn lerpOklab(a: i32, b: i32, t: f32) -> i32`, `static fn lerpSrgb(a: i32, b: i32, t: f32) -> i32`, `static fn lerpColor(a: i32, b: i32, t: f32) -> i32` [delegates to `lerpOklab`], `static fn compositeOver(fg: i32, bg: i32) -> i32`, `static fn luminance(color: i32) -> f32`, `static fn alphaOf(color: i32) -> i32`)
  - Core widget APIs take plain `i32` ARGB colors & `f32` dp/px (avoiding erased overload ambiguity & boxing in Java/DEX).
- `src/tokens/color_scheme.manda`:
  - `class ColorScheme` with all MD3e semantic `var <role>: i32` fields:
    `primary`, `onPrimary`, `primaryContainer`, `onPrimaryContainer`, `inversePrimary`,
    `secondary`, `onSecondary`, `secondaryContainer`, `onSecondaryContainer`,
    `tertiary`, `onTertiary`, `tertiaryContainer`, `onTertiaryContainer`,
    `background`, `onBackground`, `surface`, `onSurface`, `surfaceVariant`, `onSurfaceVariant`,
    `surfaceTint`, `inverseSurface`, `inverseOnSurface`,
    `error`, `onError`, `errorContainer`, `onErrorContainer`,
    `outline`, `outlineVariant`, `scrim`,
    `surfaceBright`, `surfaceDim`, `surfaceContainerLowest`, `surfaceContainerLow`,
    `surfaceContainer`, `surfaceContainerHigh`, `surfaceContainerHighest`,
    `primaryFixed`, `primaryFixedDim`, `onPrimaryFixed`, `onPrimaryFixedVariant`,
    `secondaryFixed`, `secondaryFixedDim`, `onSecondaryFixed`, `onSecondaryFixedVariant`,
    `tertiaryFixed`, `tertiaryFixedDim`, `onTertiaryFixed`, `onTertiaryFixedVariant`
  - `static fn lightBaseline() -> ColorScheme`, `static fn darkBaseline() -> ColorScheme`, `fn surfaceColorAtElevation(elevationDp: f32) -> i32`, `fn isDark() -> bool`
- `src/tokens/hct.manda`:
  - `object HctColor`: `static fn hctToArgb(hue: f32, chroma: f32, tone: f32) -> i32`, `static fn argbToHue(argb: i32) -> f32`, `static fn argbToChroma(argb: i32) -> f32`, `static fn argbToTone(argb: i32) -> f32`, `static fn schemeFromSeed(seedArgb: i32, dark: bool, contrastLevel: f32 = 0.0f) -> ColorScheme`
- `src/tokens/dynamic_color.manda`:
  - `object DynamicColor`: `static fn systemLight(ctx: Context) -> ColorScheme`, `static fn systemDark(ctx: Context) -> ColorScheme`, `static fn fromSeed(seedArgb: i32, dark: bool) -> ColorScheme`, `static fn systemScheme(ctx: Context, dark: bool) -> ColorScheme`, `static fn systemSchemeWithContrast(ctx: Context, dark: bool, contrastLevel: f32) -> ColorScheme`
- `src/tokens/type_scale.manda`:
  - `class TextStyleDef`: `sizeSp: f32`, `lineHeightSp: f32`, `letterSpacingEm: f32`, `weight: i32`, `roundAxis: f32`, `emphasized: bool`, `familyName: String`
  - `class TypeScale` with all 30 MD3e roles (`display*`, `headline*`, `title*`, `body*`, `label*` + `*Emphasized` variants).
  - `static fn defaultScale() -> TypeScale`, `fn applyToPaint(paint: Paint, style: TextStyleDef, density: f32, fontScale: f32)`
- `src/tokens/generated_tokens.manda`:
  - Grouped token objects (`ColorLightVals`, `ColorDarkVals`, `PaletteVals`, `ShapeTokenVals`, `ElevationTokenVals`, `StateLayerVals`, `MotionTokenVals`, `ExpressiveMotionVals`, `StandardMotionVals`, `ButtonTokenVals`, `IconButtonTokenVals`, `SplitButtonTokenVals`, `FabTokenVals`, `ToolbarTokenVals`, `ChipTokenVals`, `SwitchTokenVals`, `CheckboxTokenVals`, `RadioTokenVals`, `SliderTokenVals`, `ProgressTokenVals`, `LoadingTokenVals`, `NavBarTokenVals`, `NavRailTokenVals`, `ListTokenVals`, `CardTokenVals`, `DialogTokenVals`, `SheetTokenVals`, `MenuTokenVals`, `SearchTokenVals`, `TextFieldTokenVals`, `AppBarTokenVals`, `SnackbarTokenVals`, `TooltipTokenVals`, `TabTokenVals`, `TimePickerTokenVals`, `DatePickerTokenVals`, `ScrollbarTokenVals`, `ScrollFieldTokenVals`, etc. — all `static const` primitives).

### `package kora.core`
- `src/core/bounds.manda`:
  - `object BoundsConst`: `static const INF: i32 = 0x3FFFFFFF`, `static const SIZE_WRAP: f32 = -1.0f`, `static const SIZE_FILL: f32 = -2.0f`
  - `value struct WidthBounds: min: i32; max: i32` (`exact`, `atMost`, `unbounded`, `of`, `isFixed`, `hasMax`, `constrain`, `packRaw`, `unpackRaw`)
  - `value struct HeightBounds: min: i32; max: i32` (same helpers)
  - `value struct Vec2f: x: f32; y: f32`
  - `value struct Size2i: w: i32; h: i32`
  - `value struct CornerRadii: tl: f32; tr: f32; br: f32; bl: f32` (`uniform`, `topOnly`, `bottomOnly`, `startOnly`, `endOnly`, `lerp`, `isZero`, `isUniform`)
- `src/core/node_pool.manda`:
  - `static const NK_* : i32`: `NK_BOX=0, NK_ROW=1, NK_COLUMN=2, NK_FLOW=3, NK_SCROLL=4, NK_LIST=5, NK_GRID=6, NK_PAGER=7, NK_OVERLAY=8, NK_SURFACE=9, NK_TEXT=10, NK_ICON=11, NK_CUSTOM=12, NK_HOST_VIEW=13, NK_SPACER=14, NK_DIVIDER=15`
  - `static const DF_* : i32`: `DF_NONE=0, DF_MEASURE=1, DF_LAYOUT=2, DF_DRAW=4, DF_LAYER=8, DF_SEMANTICS=16, DF_CLIP=32, DF_ALL=63`
  - `static const NF_* : i32`: `NF_VISIBLE=1, NF_CLIP=2, NF_INTERACTIVE=4, NF_ENABLED=8, NF_CHECKED=16, NF_SELECTED=32, NF_FOCUSED=64, NF_PRESSED=128, NF_HOVERED=256, NF_RELAYOUT_BOUNDARY=512, NF_HAS_LAYER=1024, NF_EXPAND_FILL=2048, NF_DETACHED=4096, NF_CLICKABLE=8192, NF_LONG_CLICKABLE=16384, NF_SCROLLABLE=32768, NF_FULL_SPAN=65536, NF_FOCUSABLE=131072`
  - `static const AL_* : i32`: `AL_START=0, AL_CENTER=1, AL_END=2, AL_STRETCH=3, AL_SPACE_BETWEEN=4, AL_SPACE_AROUND=5, AL_SPACE_EVENLY=6`
  - `static const A11Y_ROLE_* : i32`: `NONE=0, BUTTON=1, TEXT=2, CHECKBOX=3, RADIO=4, SWITCH=5, SLIDER=6, TAB=7, HEADING=8, IMAGE=9, LIST=10, PROGRESS=11, DIALOG=12, EDIT_TEXT=13`
  - `interface NodeDelegate`: `onMeasure`, `onLayout`, `onDraw`, `onTouch`, `onClick`, `onTick(ctx, nodeId, dtSec) -> bool`, `onDetach`
  - `class NodePool`: flat SoA arrays (dead `rippleIdx` removed!).
    - `markDirty(id: i32, mask: i32)` bubbles `DF_MEASURE`/`DF_LAYOUT` up to the nearest `NF_RELAYOUT_BOUNDARY` ancestor (and bubbles `DF_DRAW` to `NF_HAS_LAYER` ancestors).
    - `free(id: i32)` cancels node springs and clears stale maps/flags safely.
    - Disabled nodes remain hit-test blockers in `hitTestWithMask` so touches do not fall through disabled controls or scrims.
    - `localToRootOffset` accounts for `scaleX`/`scaleY`/`rotDeg`.
    - Core methods: `alloc`, `free`, `isValid`, `appendChild`, `removeChild`, `clearChildren`, `childCount`, `markDirty`, `markDirtySubtree`, `setFlag`, `hasFlag`, `isEffectivelyVisible`, `setPadding`, `setPaddingAll`, `setMarginAll`, `setSize` (`BoundsConst.SIZE_WRAP`/`SIZE_FILL`), `setCorners`, `setCornerAll`, `setDelegate`, `getDelegate`, `setPayload`, `getPayload`, `setClick`, `getClick`, `setA11y`, `setTransform`, `hitTest`, `hitTestWithMask`.
- `src/core/signals.manda`:
  - `SignalI32`, `SignalF32` (NaN-safe `set` via `Float.floatToRawIntBits`), `SignalBool`, `SignalStr`, `SignalObj`
  - `interface FloatComputer: fn compute() -> f32`, `interface IntComputer: fn compute() -> i32`
  - `ComputedF32(fnObj: FloatComputer)`, `ComputedI32(fnObj: IntComputer)` — version-stamped push-pull computed signals (`bindContext`, `invalidate`, `get`, `subscribe` [deduped], `unsubscribe`, `subscribeCallback`, `unsubscribeCallback`, `clearSubscriptions`). Only notify when recomputed value changes; callback lists snapshot safely and execute through `ErrorBoundary.runSafe`.
  - All 5 `Signal*` types expose `bindContext`, `get`, `set`, `subscribe`, `unsubscribe(nodeId: i32)`, `subscribeCallback`, `unsubscribeCallback(cb: Runnable)`, `clearSubscriptions`.
- `src/core/context.manda`:
  - `class KoraContext`: `androidContext`, `pool`, `colors`, `typeScale`, `motionScheme`, `springs`, `density`, `fontScale`, `dark`, `rootId`, `hostView`, `cursorStack`, `errorCount`, `frameClock`, `isDisposed`, `activeThemeListeners`
  - Methods: `dp`, `sp`, `pushParent`, `popParent`, `currentParent`, `attachToParent`, `beginMount`, `endMount`, `requestFrame`, `requestTick`, `setColors`, `setDark`, `setMotionScheme`, `onThemeChanged`, `removeThemeListener`, `notifyThemeChanged`, `markDirty`, `dispose`
  - Scoped active context: `static fn active() -> KoraContext`, `static fn setActive(ctx: KoraContext) -> KoraContext` (safe stack/save-restore on interleaved mounts).
- `src/core/frame_clock.manda`:
  - `class FrameClock implements Choreographer.FrameCallback`: single frame loop per `KoraContext`, auto-stops when idle, ticks `SpringBank` + active `tickNodes` + `InfiniteTransitionManager`/`SharedElementState`, exposes `pause()`/`resume()`, `var lastFrameTimeNanos: i64`, `static fn getDurationScale() -> f32`, `static fn areAnimatorsEnabled() -> bool` (API 33+ `ValueAnimator` with `Settings.Global.ANIMATOR_DURATION_SCALE` fallback). Seeds first-frame `dt` from cached `Display.getRefreshRate()`.
- `src/core/host_view.manda`:
  - `class KoraHostView extends ViewGroup`: pure-Kora `RenderNode` drawing on API 31+ with on-demand native `EditText`/host `View` islands. `FOCUS_AFTER_DESCENDANTS`, tracks `hasWindowFocus()` + `pendingImeView`, defers `hideIme` on `ACTION_DOWN` when targeting another text input, skips non-interactive siblings in `isOccludedByLaterSibling`, preserves focus on temporary clip during IME/scroll animation.
  - Methods: `bindContext(ctx: KoraContext)`, `mountRoot(rootId: i32)`, `addIslandView(nodeId: i32, v: View)` (early-returns when `existing == v`), `removeIslandView(nodeId: i32)`, `requestImeForView(v: View, retries: i32 = 4) -> void` (API 31+ `WindowInsetsController.show(ime())` + `imm.showSoftInput(v, 0)` fallback, layout/window-focus retries), `hideImeForView(v: View) -> void`, `bringFocusedIslandIntoView(v: View) -> void`, `setOnBackHandler(cb: Runnable)`, `triggerBack() -> bool`.
- `src/core/gestures.manda`:
  - `class GestureArena` (touch slop, linear-safe `VelocityTracker` / `MotionEvent.obtain` lifecycle, pointer capture, click / long-press / drag axis locking, nested scroll handoff).
- `src/core/error_boundary.manda`:
  - `object ErrorBoundary`: `static fn runSafe(ctx: KoraContext, label: String, action: Runnable) -> bool`, `static fn drawFallbackCard(canvas: Canvas, w: f32, h: f32, msg: String, density: f32)` (cached `Paint`/`RectF`, theme-aware fallback, clipped/ellipsized text).
- `src/core/a11y.manda`:
  - `class KoraAccessibilityProvider extends AccessibilityNodeProvider`: bridges `NodePool` roles (`HEADING`, `DIALOG`, `EDIT_TEXT`, `RangeInfo` for slider/progress), disables focus on disabled controls, wraps actions in `ErrorBoundary.runSafe`, dispatches `ACTION_UP` on synthetic drag end.
- `src/core/haptics.manda`:
  - `object KoraHaptics`: pure API 31+ `HapticFeedbackConstants` wrapper with API 34+ fallbacks — `perform`, `performWithFallback`, `confirm`, `reject`, `segmentTick`, `segmentFrequentTick`, `gestureThresholdActivate`, `toggleOn`, `toggleOff`, `longPress`, `keyboardTap`, `dragStart`, `gestureStart`, `gestureEnd`, `clockTick`, `contextClick`, `virtualKey`, `textHandleMove`.

### `package kora.motion`
- `src/motion/spring_bank.manda`:
  - `value struct SpringState: value: f32; velocity: f32`
  - `object SpringMath`: `stepSeconds(value, velocity, target, stiffness, dampingRatio, dtSec) -> SpringState`, `estimateDurationNanos(...)`
  - `class SpringBank`: flat SoA slots with per-slot visibility thresholds; `animate`, `animateWithVelocity`, `animateWithThreshold(nodeId, slotKey, from, target, stiffness, damping, valueEps, velEps) -> i32`, `snapTo(handle, value)`, `getValue`, `isSettled`, `tickAll(dtSec)`, `cancelNode`, `cancelSlot`, `clear`. Respects `FrameClock.getDurationScale()`.
- `src/motion/easing.manda`:
  - `object Easing`: MD3 cubic-bezier solver with `NaN` guard & vertical extrema clamp, `PathEasing` (incl. 2-segment Material `emphasizedPath`), `ArcSpline`/`MonoSpline`.
- `src/motion/motion_scheme.manda`:
  - `class MotionScheme`: `static fn expressive() -> MotionScheme`, `static fn standard() -> MotionScheme`.
- `src/motion/decay.manda`:
  - `object DecayMath`: spline-based fling calculator + `exponentialDecay*`.
  - `class FlingController`: unified frame-clock-driven fling controller — `start(pos: f32, velPxPerSec: f32, density: f32, frameTimeNanos: i64)`, `sample(frameTimeNanos: i64) -> f32`, `velocity(frameTimeNanos: i64) -> f32`, `isFinished(frameTimeNanos: i64) -> bool`, `stop()`.
- `src/motion/nav_transitions.manda`:
  - `object NavTransitions`: `sharedAxisXProgress`, `sharedAxisXProgressRtl(..., isRtl: bool)`, `fadeThroughAlpha/Scale` (exact `90/210/50ms`), `predictiveBackTransform`.
- `src/motion/transitions.manda`:
  - Per-channel `TransitionSpec`, `TransitionMath.lerpOklab`, `Animatable`, `TweenSpec`/`SnapSpec`/`KeyframesSpec`/`RepeatableSpec`/`InfiniteRepeatableSpec`, `TransitionState`, `InfiniteTransitionManager`, `SharedElementState`.

### `package kora.gfx`
- `src/gfx/packed_assets.manda`: zlib-9 + Base64 packed `shapes.bin` & `icons.bin` decoded at runtime (zero `comptime embedBytes`).
- `src/gfx/shapes.manda`, `src/gfx/polygon_builder.manda`, `src/gfx/morph.manda`, `src/gfx/corner_morph.manda`:
  - All 35 `MaterialShapes` (`MaterialShapesLib`), `ShapeMorph` (winding normalization, seam closure, feature-angle mapping, `calculateMaxBounds`, LRU cache), `CornerMorphState` (`syncScheme(ms: MotionScheme)`, `snapCorners(tl, tr, br, bl)`, `SpringMath`-backed math).
- `src/gfx/icons.manda`, `src/gfx/symbol_ids.manda`, `src/gfx/fonts.manda`:
  - `KoraIcons` (212 Material Symbols Rounded, RTL auto-mirror helper, optional variable-font delegation), `Symbol.*` IDs, embedded Google Sans Flex + Google Sans Cyrillic subsets.
- `src/gfx/ripple.manda`:
  - `class RippleState`: `init(bounded: bool)`, `var radiusDp: f32 = -1.0f`, `var useSparkle: bool = false` (clean flat MD3 press ripple by default matching `material3-ripple`; AGSL sparkle opt-in only!), `fn setRadiusDp(dp: f32) -> void`, auto-centers when `!bounded`, circular `drawStateLayer` when unbounded, smooth `15/45/150ms` hover/focus/drag transitions.
- `src/gfx/effects.manda`: API 31+ `RenderEffect` blur, shadows, and `RenderNode` outline/clip helpers.

### `package kora.text`
- `src/text/{span_style,rich_text,bullet_span,annotations,layout_cache}.manda`:
  - `SpanSpec`, `RichTextBuilder`, `ShapeBulletSpan`, annotations, and `TextLayoutCache` (keyed including LTR/RTL layout direction).

## 3. `package kora.layout`
- `src/layout/flex.manda` (`KoraLayout`: `box`, `column`, `row`, `spacer`, `overlay`, `setWeight`, etc.), `src/layout/flow.manda` (`FlowLayout` / `KoraLayout.flow`)
- `src/layout/scroll.manda` (`KoraScroll` / `KoraLayout.vScroll`, `hScroll` — unified `FlingController`, real `EdgeEffect`, `scrollTo`, `userScrollEnabled`, RTL)
- `src/layout/pager.manda` (`KoraPager` — unified `FlingController`, `MotionScheme` spring, `beyondViewportPageCount`, `pageSpacing`, `contentPadding`)
- `src/layout/keyed_list.manda` (`KeyedAdapter`, `KeyedList` — `onDetach` cleanup, variable-height scroll-anchor stability, `scrollToIndex`, `contentPadding`, `setOnScrollChanged`)
- `src/layout/keyed_grid.manda` (`GridSpanLookup`, `KeyedGrid` — span rounding, `onDetach` cleanup)
- `src/layout/animated.manda` (`AnimatedVisibility`, `Crossfade`, `AnimatedContent`, `NavTransitionHost` with velocity-preserving mid-flight retargeting & RTL `isRtl`)
- `src/layout/insets.manda` (`KoraInsets`):
  - `static var lastSysLeft: i32`, `lastSysTop: i32`, `lastSysRight: i32`, `lastSysBottom: i32`, `lastImeBottom: i32` updated live inside `onApplyWindowInsets` (plus API 31+ `WindowInsetsAnimation.Callback` for per-frame IME sync and `displayCutout()`).
  - Non-destructive base padding preservation; auto-calls `hv.bringFocusedIslandIntoView(focused)` when `lastImeBottom` grows.
  - `applySystemInsets(view: View, ctx: KoraContext, targetNodeId: i32)` + getter fallbacks (`getTopInset`, `getBottomInset`, `getLeftInset`, `getRightInset`, `getImeBottom`).

## 4. `package kora.adaptive`
- `src/adaptive/window_size_class.manda`: `WindowSizeClass` (compact/medium/expanded/large breakpoints, `equals`/`hashCode`).
- `src/adaptive/adaptive_info.manda`: `Posture` (`hingeList`, `flat()`, `isTabletop`, `isBook`), `WindowAdaptiveInfo` (API 30+ `getCurrentWindowMetrics()`, separating hinge checks).
- `src/adaptive/navigation_suite.manda`: `NavigationSuiteScaffold` (switches between `ShortNavigationBar`, `FloatingNavigationBar`, `NavigationRail`/`WideNavigationRail` using upstream breakpoints, lazy chrome allocation, rail badge forwarding).
- `src/adaptive/pane_scaffolds.manda`: `AdaptStrategy`, `PaneExpansionState`, `PaneLayoutMath`, `ListDetailPaneScaffold`, `SupportingPaneScaffold`, `ThreePaneScaffold` (tabletop split, 2-pane at `840dp`, 3-pane at `1200dp`, draggable dividers with `>= 48dp` target, `LEVITATE` surface/shape/elevation).

## 5. `package kora.host`
- `src/host/standalone.manda`:
  - `abstract class KoraActivity extends Activity`: sets edge-to-edge (`setDecorFitsSystemWindows(false)`, guards deprecated bar-color APIs on API 35+) and `SOFT_INPUT_ADJUST_RESIZE`, creates `KoraContext` + `KoraHostView`, brackets `onCreateUi(ctx)` with `KoraContext.setActive(ctx)` + `defer`, handles `onPause`/`onResume` (pausing/resuming `FrameClock`), `onConfigurationChanged` (dark/fontScale/rotation/locale), API 33 `OnBackInvokedCallback` fallback + API 34+ `OnBackAnimationCallback` with `!isFinishing()`, and disposes `KoraContext` in `onDestroy()`. Subclasses implement `onCreateUi(ctx: KoraContext) -> i32`.
- `src/host/extera_adapter.manda`:
  - `object KoraExteraAdapter`: strictly optional drop-in bridge with zero dependencies on `com.exteragram.*` / `org.telegram.*`.
  - Methods: `createContext(ctx, seedColor, dark) -> KoraContext`, `mountInto(parent, koraCtx, rootId) -> KoraHostView`, `mountWith(...)`, `updateRoot(...)`, `syncThemeSeed(koraCtx, accentArgb, bgArgb)` (HCT tone `< 50` / `0.184f` luminance), `syncFromColors(koraCtx, primaryArgb, surfaceArgb, dark)` (updates all surface/outline roles cleanly), `onPause`/`onResume`, `detachAndDispose(koraCtx)`.

## 6. `package kora.md3e`
- `primitives.manda`: `Md3eStyle`, `Surface`, `Text`, `RichText`, `Icon`, `Divider`, `Badge`, `BadgedBox`, `Scrim`, `DragHandle`, `VerticalDragHandle`.
- `actions.manda`: `Button`, `IconButton`, `IconToggleButton`, `ToggleButton`, `ButtonGroup`, `SplitButton`, `Fab`, `ExtendedFab`, `FabMenu`.
- `selection.manda`: `Checkbox` (incl. `TriState` + `isError`), `RadioButton`, `Switch` (horizontal drag + `40dp` unbounded ripple), `Chip` (Assist/Filter/Input/Suggestion/People, `48dp` min touch target), `Slider`, `CenteredSlider`, `VerticalSlider`, `RangeSlider` (discrete `steps`).
- `indicators.manda`: `LoadingIndicator`, `ContainedLoadingIndicator`, `LinearWavyProgress`, `CircularWavyProgress` (exact MD3e wavy cycles, rotation continuity, `durationScale`).
- `inputs.manda`: `TextField` (incl. `tonalConnected`), `OutlinedTextField`, `SecureTextField` / `OutlinedSecureTextField`, `ScrollField` (zero full-container ripple, unified `FlingController`, `requestImeForView`).
- `containers.manda`: `Card`, `ListItem`, `SegmentedListItem` (single press ripple gated strictly on click/toggle), `Carousel` (`FlingController`, `MotionScheme`), `PullToRefresh`, `SwipeToDismissBox`.
- `navigation.manda`: `NavigationBar`, `ShortNavigationBar`, `FloatingNavigationBar`, `NavigationRail`, `WideNavigationRail`, `ModalWideNavigationRail`, `TabRow`, `PrimaryScrollableTabRow`, `SecondaryScrollableTabRow`, `FloatingToolbar`, `DockedToolbar`, `AppBar`, `SearchBar` / `SearchTopAppBar`.
- `overlays.manda`: `ModalBottomSheet`, `BottomSheetScaffold`, `AlertDialog`, `BasicAlertDialog`, `Snackbar` / `SnackbarHost`, `KoraMenu`, `ExposedDropdownMenu`, `Tooltip`, `DatePicker`, `TimePicker`, `InteractiveScrollbar`.
- `extras.manda`: `DrawerValue`, `DrawerSheet`, `NavigationDrawerItem`, `ModalNavigationDrawer`, `PermanentNavigationDrawer`, `DismissibleNavigationDrawer`, `SingleChoiceSegmentedButtonRow`, `MultiChoiceSegmentedButtonRow`, `LinearProgressIndicator`, `CircularProgressIndicator`, `Scaffold`, `AppBarRow`, `AppBarColumn`, `DateInput`, `DateRangeInput`, `DatePickerDialog`, `TimePickerDialog` (real `EditText` islands in `MODE_INPUT`), `SearchView`, `SlimScrollbar`, `Label`, `TouchTarget`, `PrecisionPointer`, `TimeFormat`, `CalendarLocale`, `DateInputUtil`.

## 7. Compiler Plugin (`kora_plugin.wasm` v1.1.0, ABI `1`)
- Modular Rust Wasmtime Component Model plugin (`plugin/src/`), with tables generated via `tools/gen_plugin_tables.py`.
- 5 phases: `map-foreign`, `frontend`, `check`, `lower`, `pack`.
- 7 attributes: `@kora_component`, `@kora_state`, `@kora_preview(...)`, `@kora_draw`, `@kora_measure`, `@kora_frame_hot`, `@kora_error_boundary`.
- Diagnostics: `KORA001`–`KORA012` (with Levenshtein fuzzy quick-fixes) and `45+` `.kora` DSL widgets.
- Options: `previews`, `preview-exported`, `strict-tokens`, `strict-ripples`, `strict-ime`, `error-boundaries`, `emit-report`, `compose-parity`, `minify-kora`.
