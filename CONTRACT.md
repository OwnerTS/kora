# Kora Framework — Canonical Cross-Module Contract (GL-26, Android 12+ / API 31+)

ALL subagents MUST follow these exact package names, class names, method signatures, and GL-26 rules so every module compiles together on the first integration pass.

## 0. Hard GL-26 Rules
- Canonical style: `val` / `var`, `fn` (sync default), `#` comments, `when ... -> ... else ->`, `&&` / `||` / `!`, `expr?`, `expr orelse fallback`, `null` / `void`.
- NO `/* */` block comments, NO `"""` multiline strings, NO `0o`, NO `++`/`--`, NO `if` as expression (use `cond ? a : b`).
- NO `$` in user identifiers!
- **ALWAYS parenthesize bitwise operations** when mixing with arithmetic/comparisons: `((a & 0xFF) == 0)`, `((x << 8) | y)`.
- **NO erased DEX overload collisions**: e.g., `NodeId` erases to `I` (same as `i32`, `enum`), `Dp`/`Sp`/`ColorArgb` erase to `F`/`I`, 2-field packed `value struct`s erase to `J` (same as `i64`). Give distinct method names when overloads differ only by wrapper/enum/primitive!
- **Imports**: Every non-`std` import MUST be used (otherwise `manda check` fails). Avoid duplicate leaf names without `as`.
- **No Kotlin/AndroidX/Compose/Coroutines/SlotTable/Modifier.Node/MD2 Icons!**
- **API 31+ baseline** (`minSdk = 31`, `targetSdk = 36`). Always guard API 33+ (`RuntimeShader`), API 34+ (`OnBackAnimationCallback`, Chroma6) with `if api >= 33:` / `if api >= 34:`.
- **IMPORTANT GL-26 `manda f72e94` rule**: Top-level `const` is NOT exported across files in a `package`. Always use `static const` inside `class`/`object` (`NodePool.NK_BOX`, `NodePool.DF_MEASURE`, `NodePool.NF_VISIBLE`, `NodePool.AL_CENTER`, `MaterialShapesLib.SHAPE_CIRCLE`, `Symbol.HOME`, `ButtonTokenVals.*`).
- **NodeDelegate / NodePool**: Reference `NodePool.NK_*`, `NodePool.DF_*`, `NodePool.NF_*`, `NodePool.AL_*`.
- **Icons**: ONLY `kora.gfx.Symbol.*` (212 real Material Symbols Rounded; check `src/gfx/symbol_ids.manda` for exact names — e.g., `Symbol.WAND_STARS`, `Symbol.STARS`, `Symbol.KEYBOARD_ARROW_DOWN`, `Symbol.LIGHT_MODE`, `Symbol.DARK_MODE`, NOT legacy `AUTO_AWESOME`/`EXPAND_MORE`).
- **Binary assets**: `shapes.bin` & `icons.bin` are zlib-9 + Base64 packed inside `src/gfx/packed_assets.manda` (never `comptime embedBytes` on huge files).
- **Wave 1 compile status**: All 32 files in `src/{tokens,motion,core,gfx,text}` pass `manda check` (194ms) and `manda build` (241ms).

## 1. Exact Packages & Ownership

| Package | Directory | Owner Wave/Agent |
| :--- | :--- | :--- |
| `kora.tokens` | `src/tokens/` | Agent D (core tokens/HCT/TypeScale) + Agent A (`generated_tokens.manda`) |
| `kora.core` | `src/core/` | Agent C |
| `kora.motion` | `src/motion/` | Agent C |
| `kora.gfx` | `src/gfx/` | Agent D + Agent A (`assets/bin/shapes.bin`, `assets/bin/icons.bin`, `src/gfx/symbol_ids.manda`) |
| `kora.text` | `src/text/` | Agent D |
| `kora.layout` | `src/layout/` | Agent E |
| `kora.host` | `src/host/` | Agent E |
| `kora.md3e` | `src/md3e/` | Agent F (`primitives`, `actions`, `selection`, `indicators`), Agent G (`inputs`, `containers`), Agent H (`navigation`, `overlays`) |

## 2. Core Primitive Types & Value Structs

### `package kora.tokens`
- `src/tokens/units.manda`:
  - `value struct Dp: value: f32` (`static fn of(v: f32) -> Dp`, `inline fn px(density: f32) -> f32`)
  - `value struct Sp: value: f32` (`static fn of(v: f32) -> Sp`, `inline fn px(density: f32, fontScale: f32) -> f32`)
  - `value struct ColorArgb: argb: i32` (`static fn of(v: i32) -> ColorArgb`, `static fn rgb(r: i32, g: i32, b: i32) -> ColorArgb`, `static fn argb(a: i32, r: i32, g: i32, b: i32) -> ColorArgb`, `static fn withAlpha(color: i32, alpha: f32) -> i32`, `static fn lerpColor(a: i32, b: i32, t: f32) -> i32`, `static fn compositeOver(fg: i32, bg: i32) -> i32`, `static fn luminance(color: i32) -> f32`, `static fn alphaOf(color: i32) -> i32`)
  - Note: Core widget APIs take plain `i32` ARGB colors & `f32` dp/px (avoiding erased overload ambiguity & boxing in Java/DEX!). `Dp`, `Sp`, `ColorArgb` are helpers.
- `src/tokens/color_scheme.manda`:
  - `class ColorScheme` with ALL 36+ MD3e semantic `var <role>: i32` fields:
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
  - `static fn lightBaseline() -> ColorScheme`
  - `static fn darkBaseline() -> ColorScheme`
  - `fn surfaceColorAtElevation(elevationDp: f32) -> i32`
  - `fn isDark() -> bool`
- `src/tokens/hct.manda`:
  - `object HctColor`: `static fn hctToArgb(hue: f32, chroma: f32, tone: f32) -> i32`, `static fn argbToHue(argb: i32) -> f32`, `static fn argbToChroma(argb: i32) -> f32`, `static fn argbToTone(argb: i32) -> f32`, `static fn schemeFromSeed(seedArgb: i32, dark: bool) -> ColorScheme`
- `src/tokens/dynamic_color.manda`:
  - `object DynamicColor`: `static fn systemLight(ctx: Context) -> ColorScheme`, `static fn systemDark(ctx: Context) -> ColorScheme`, `static fn fromSeed(seedArgb: i32, dark: bool) -> ColorScheme`, `static fn systemScheme(ctx: Context, dark: bool) -> ColorScheme`
- `src/tokens/type_scale.manda`:
  - `class TextStyleDef`: `sizeSp: f32`, `lineHeightSp: f32`, `letterSpacingEm: f32`, `weight: i32`, `roundAxis: f32`, `emphasized: bool`, `familyName: String`
  - `class TypeScale` with all 30 MD3e roles: `displayLarge/Medium/Small`, `headlineLarge/Medium/Small`, `titleLarge/Medium/Small`, `bodyLarge/Medium/Small`, `labelLarge/Medium/Small` + `*Emphasized` variants!
  - `static fn defaultScale() -> TypeScale`
  - `fn applyToPaint(paint: Paint, style: TextStyleDef, density: f32, fontScale: f32)`
- `src/tokens/generated_tokens.manda` (generated by Agent A `tools/gen_tokens.py`):
  - `object Md3Tokens` (or grouped objects: `ColorLightVals`, `ColorDarkVals`, `PaletteVals`, `ShapeTokenVals`, `ElevationTokenVals`, `StateLayerVals`, `MotionTokenVals`, `ExpressiveMotionVals`, `StandardMotionVals`, `ButtonTokenVals`, `IconButtonTokenVals`, `SplitButtonTokenVals`, `FabTokenVals`, `ToolbarTokenVals`, `ChipTokenVals`, `SwitchTokenVals`, `CheckboxTokenVals`, `RadioTokenVals`, `SliderTokenVals`, `ProgressTokenVals`, `LoadingTokenVals`, `NavBarTokenVals`, `NavRailTokenVals`, `ListTokenVals`, `CardTokenVals`, `DialogTokenVals`, `SheetTokenVals`, `MenuTokenVals`, `SearchTokenVals`, `TextFieldTokenVals`, `AppBarTokenVals`, `SnackbarTokenVals`, `TooltipTokenVals`, `TabTokenVals`, `TimePickerTokenVals`, `DatePickerTokenVals`, `ScrollbarTokenVals`, `ScrollFieldTokenVals` — all `const` primitive values!).

### `package kora.core`
- `src/core/bounds.manda`:
  - `value struct WidthBounds: min: i32; max: i32` (packed `J`! `INF = 0x3FFFFFFF`)
  - `value struct HeightBounds: min: i32; max: i32` (packed `J`!)
  - `value struct Vec2f: x: f32; y: f32` (packed `J`!)
  - `value struct Size2i: w: i32; h: i32` (packed `J`!)
  - `value struct CornerRadii: tl: f32; tr: f32; br: f32; bl: f32` (helpers `uniform(r)`, `topOnly(r)`, `bottomOnly(r)`, `startOnly(r)`, `endOnly(r)`, `lerp(a, b, t)`)
  - Helper functions: `WidthBounds.exact(px)`, `WidthBounds.atMost(px)`, `WidthBounds.unbounded()`, `WidthBounds.constrain(v)`, `WidthBounds.isFixed() -> bool` (same for `HeightBounds`).
- `src/core/node_pool.manda`:
  - Node kinds (`const NK_* : i32`): `NK_BOX=0, NK_ROW=1, NK_COLUMN=2, NK_FLOW=3, NK_SCROLL=4, NK_LIST=5, NK_GRID=6, NK_PAGER=7, NK_OVERLAY=8, NK_SURFACE=9, NK_TEXT=10, NK_ICON=11, NK_CUSTOM=12, NK_HOST_VIEW=13, NK_SPACER=14, NK_DIVIDER=15`
  - Dirty flags (`const DF_* : i32`): `DF_NONE=0, DF_MEASURE=1, DF_LAYOUT=2, DF_DRAW=4, DF_LAYER=8, DF_SEMANTICS=16, DF_CLIP=32, DF_ALL=63`
  - Node flags (`const NF_* : i32`): `NF_VISIBLE=1, NF_CLIP=2, NF_INTERACTIVE=4, NF_ENABLED=8, NF_CHECKED=16, NF_SELECTED=32, NF_FOCUSED=64, NF_PRESSED=128, NF_HOVERED=256, NF_RELAYOUT_BOUNDARY=512, NF_HAS_LAYER=1024, NF_EXPAND_FILL=2048, NF_DETACHED=4096, NF_CLICKABLE=8192, NF_LONG_CLICKABLE=16384, NF_SCROLLABLE=32768, NF_FULL_SPAN=65536, NF_FOCUSABLE=131072`
  - Alignment constants (`const AL_* : i32`): `AL_START=0, AL_CENTER=1, AL_END=2, AL_STRETCH=3, AL_SPACE_BETWEEN=4, AL_SPACE_AROUND=5, AL_SPACE_EVENLY=6`
  - `interface NodeDelegate`:
    - `fn onMeasure(ctx: KoraContext, nodeId: i32, wBounds: WidthBounds, hBounds: HeightBounds) -> Size2i`
    - `fn onLayout(ctx: KoraContext, nodeId: i32, w: i32, h: i32) -> void`
    - `fn onDraw(ctx: KoraContext, nodeId: i32, canvas: Canvas, w: f32, h: f32) -> void`
    - `fn onTouch(ctx: KoraContext, nodeId: i32, action: i32, x: f32, y: f32, rawX: f32, rawY: f32) -> bool`
    - `fn onClick(ctx: KoraContext, nodeId: i32) -> void`
    - `fn onTick(ctx: KoraContext, nodeId: i32, dtSec: f32) -> bool`  (returns `true` if still animating!)
    - `fn onDetach(ctx: KoraContext, nodeId: i32) -> void`
  - `class NodePool`: flat SoA arrays (`parent`, `firstChild`, `lastChild`, `prevSibling`, `nextSibling`, `kind`, `flags`, `dirtyFlags`, `x`, `y`, `w`, `h`, `measuredW`, `measuredH`, `lastWB`, `lastHB`, `padL`, `padT`, `padR`, `padB`, `marL`, `marT`, `marR`, `marB`, `minW`, `minH`, `maxW`, `maxH`, `prefW`, `prefH`, `weight`, `gap`, `crossGap`, `mainAlign`, `crossAlign`, `colSpan`, `bgColor`, `fgColor`, `borderColor`, `borderWidth`, `cornerTL`, `cornerTR`, `cornerBR`, `cornerBL`, `elevation`, `alpha`, `scaleX`, `scaleY`, `transX`, `transY`, `rotDeg`, `scrollX`, `scrollY`, `shapeId`, `rippleIdx`, `delegates: IntObjMap`, `payloads: IntObjMap`, `tags: IntObjMap`, `renderNodes: IntObjMap`, `a11yLabels: IntObjMap`, `a11yRoles: IntList`, `clickHandlers: IntObjMap`, `freeList: IntList`).
  - Core methods on `NodePool`:
    - `alloc(kind: i32) -> i32`, `free(id: i32)`, `isValid(id: i32) -> bool`
    - `appendChild(parentId: i32, childId: i32)`, `removeChild(childId: i32)`, `clearChildren(parentId: i32)`, `childCount(parentId: i32) -> i32`
    - `markDirty(id: i32, mask: i32)` (bubbles `DF_MEASURE` up to nearest `NF_RELAYOUT_BOUNDARY`!)
    - `setFlag(id: i32, flag: i32, on: bool)`, `hasFlag(id: i32, flag: i32) -> bool`
    - `setPadding(id: i32, l: f32, t: f32, r: f32, b: f32)`, `setPaddingAll(id: i32, v: f32)`, `setMarginAll(id: i32, v: f32)`
    - `setSize(id: i32, w: f32, h: f32)` (`-1.0f` = wrap, `-2.0f` = match/fill!)
    - `setCorners(id: i32, tl: f32, tr: f32, br: f32, bl: f32)`, `setCornerAll(id: i32, r: f32)`
    - `setDelegate(id: i32, d: NodeDelegate)`, `getDelegate(id: i32) -> NodeDelegate`
    - `setPayload(id: i32, obj: Object)`, `getPayload(id: i32) -> Object`
    - `setClick(id: i32, fnObj: Runnable)`, `getClick(id: i32) -> Runnable`
    - `setA11y(id: i32, role: String, label: String)`
    - `setTransform(id: i32, tx: f32, ty: f32, sx: f32, sy: f32, rot: f32, alpha: f32)`
    - `hitTest(rootId: i32, x: f32, y: f32) -> i32`
- `src/core/signals.manda`:
  - `class SignalI32`: `get() -> i32`, `set(v: i32)`, `subscribe(nodeId: i32, dirtyMask: i32)`, `subscribeCallback(cb: Runnable)`, `clearSubscriptions()`
  - `class SignalF32`: `get() -> f32`, `set(v: f32)`, `subscribe(nodeId: i32, dirtyMask: i32)`, `subscribeCallback(cb: Runnable)`
  - `class SignalBool`: `get() -> bool`, `set(v: bool)`, `toggle()`, `subscribe(nodeId: i32, dirtyMask: i32)`, `subscribeCallback(cb: Runnable)`
  - `class SignalStr`: `get() -> String`, `set(v: String)`, `subscribe(nodeId: i32, dirtyMask: i32)`, `subscribeCallback(cb: Runnable)`
  - `class SignalObj`: `get() -> Object`, `set(v: Object)`, `subscribe(nodeId: i32, dirtyMask: i32)`, `subscribeCallback(cb: Runnable)`
  - Note: Every `Signal*` optionally binds to `KoraContext` (via `bindContext(ctx)`) so `set()` batches notification through `ctx.requestFrame()` and marks `nodeId` dirty surgically!
- `src/core/context.manda`:
  - `class KoraContext`:
    - `var androidContext: Context`
    - `var pool: NodePool`
    - `var colors: ColorScheme`
    - `var typeScale: TypeScale`
    - `var motionScheme: MotionScheme`
    - `var springs: SpringBank`
    - `var density: f32`
    - `var fontScale: f32`
    - `var dark: bool`
    - `var rootId: i32 = -1`
    - `var hostView: View = null`
    - `var cursorStack: IntList`
    - `var errorCount: i32 = 0`
    - `var frameClock: FrameClock`
    - `var isDisposed: bool = false`
    - `var activeThemeListeners: ArrayList` (notified on `setColors` / `setDark` / `setMotionScheme`!)
    - Methods: `dp(v: f32) -> f32`, `sp(v: f32) -> f32`, `pushParent(id: i32)`, `popParent() -> i32`, `currentParent() -> i32`, `attachToParent(id: i32)`, `beginMount(parentId: i32)`, `endMount()`, `requestFrame()`, `requestTick(nodeId: i32)`, `setColors(cs: ColorScheme)`, `setMotionScheme(ms: MotionScheme)`, `onThemeChanged(cb: Runnable)`, `notifyThemeChanged()`, `markDirty(id: i32, mask: i32)`, `dispose()`
    - Static thread-safe/scoped active context helper: `static fn active() -> KoraContext`, `static fn setActive(ctx: KoraContext) -> KoraContext`
- `src/core/frame_clock.manda`:
  - `class FrameClock implements Choreographer.FrameCallback` — single frame loop per `KoraContext`, auto-stops when idle (0% CPU!), ticks `SpringBank` + active `tickNodes`, flushes dirty `RenderNode`s (API 29+/31+), records `std.bench` stats (`lastFrameUs`, `avgFrameUs`, `jank120Count`, `fps`).
- `src/core/host_view.manda`:
  - `class KoraHostView extends ViewGroup` (or `View` wrapped by lightweight `KoraHostView` that extends `ViewGroup` with 0 children in pure-Kora mode and mounts native `EditText`/host `View` islands ONLY when `addIslandView` is called! Draws Kora tree using hardware `RenderNode` on API 31+!).
  - `fn bindContext(ctx: KoraContext)`, `fn mountRoot(rootId: i32)`, `fn addIslandView(nodeId: i32, v: View)`, `fn removeIslandView(nodeId: i32)`, `fn setOnBackHandler(cb: Runnable)`.
- `src/core/gestures.manda`:
  - `class GestureArena` (touch slop, `VelocityTracker`, pointer capture, single-click / long-press / drag axis locking, nested scroll `requestDisallowInterceptTouchEvent` handoff).
- `src/core/error_boundary.manda`:
  - `object ErrorBoundary`: `static fn runSafe(ctx: KoraContext, label: String, action: Runnable) -> bool`, `static fn drawFallbackCard(canvas: Canvas, w: f32, h: f32, msg: String, density: f32)`.
- `src/core/a11y.manda`:
  - `class KoraAccessibilityProvider extends AccessibilityNodeProvider` (bridges `NodePool` `a11yLabels`/`a11yRoles` + `ACTION_CLICK` / `ACTION_SCROLL_*` to TalkBack).

### `package kora.motion`
- `src/motion/spring_bank.manda`:
  - `value struct SpringState: value: f32; velocity: f32` (packed `J`, matches Compose `Motion`!)
  - `object SpringMath`: `static fn stepSeconds(value: f32, velocity: f32, target: f32, stiffness: f32, dampingRatio: f32, dtSec: f32) -> SpringState` (exact analytical ODE from `SpringSimulation.kt`: overdamped, critically damped, underdamped!)
  - `class SpringBank`: flat SoA active spring slots! `animate(nodeId: i32, slotKey: i32, from: f32, target: f32, stiffness: f32, damping: f32) -> i32`, `getValue(handle: i32, fallback: f32) -> f32`, `isSettled(handle: i32) -> bool`, `tickAll(dtSec: f32) -> bool`, `cancelNode(nodeId: i32)`, `clear()`.
- `src/motion/easing.manda`:
  - `object Easing`: exact MD3 cubic-bezier solver (`emphasized`, `emphasizedAccelerate`, `emphasizedDecelerate`, `standard`, `standardAccelerate`, `standardDecelerate`, `linear`, `fastOutSlowIn`, `cubic(x1, y1, x2, y2, t)`).
- `src/motion/motion_scheme.manda`:
  - `class MotionScheme`: `defaultSpatialDamping/Stiffness`, `fastSpatialDamping/Stiffness`, `slowSpatialDamping/Stiffness`, `defaultEffectsDamping/Stiffness`, `fastEffectsDamping/Stiffness`, `slowEffectsDamping/Stiffness`, `isExpressive: bool`.
  - `static fn expressive() -> MotionScheme`, `static fn standard() -> MotionScheme` (exact values from `ExpressiveMotionTokens.kt` and `StandardMotionTokens.kt`!).
- `src/motion/decay.manda`:
  - `object DecayMath`: spline-based fling calculator (`flingDistance`, `flingDurationMs`, `sampleFlingPos`, `sampleFlingVel` matching `FlingCalculator.kt`).
- `src/motion/nav_transitions.manda`:
  - `object NavTransitions`: `sharedAxisXProgress`, `fadeThroughAlpha/Scale`, `predictiveBackTransform` (exact curve from `NavigationTransitions.kt`).

### `package kora.gfx`
- `src/gfx/shapes.manda` + `src/gfx/morph.manda` + `src/gfx/corner_morph.manda`:
  - `class ShapePolygon` (flat `[f32]` cubics: `n * 8` floats `[ax,ay, c1x,c1y, c2x,c2y, bx,by]`), loaded from `assets/bin/shapes.bin` via `comptime embedBytes`!
  - `const SHAPE_* : i32` constants for all 35 `MaterialShapes` (`SHAPE_CIRCLE=0 .. SHAPE_HEART=34`)!
  - `object MaterialShapesLib`: `static fn get(shapeId: i32) -> ShapePolygon`, `static fn writePath(shapeId: i32, outPath: Path, cx: f32, cy: f32, size: f32, rotDeg: f32)`, `static fn nameOf(shapeId: i32) -> String`, `static fn count() -> i32` (`35`).
  - `class ShapeMorph`: `init(fromShapeId: i32, toShapeId: i32)` (resamples both flat cubic loops to matched count via arc-length, zero-alloc morph interpolation into `Path`!), `fn writeMorphedPath(progress: f32, outPath: Path, cx: f32, cy: f32, size: f32, rotDeg: f32)`.
  - `class CornerMorphState`: momentum-reversing 4-corner radius morph (from `AnimatedShape.kt`) + `opticalCenterOffset(w, h, tl, tr, br, bl)`.
- `src/gfx/icons.manda` + `src/gfx/symbol_ids.manda` (generated by Agent A):
  - `object KoraIcons`: **Material Symbols Rounded** binary pack decoder (`comptime embedBytes("../../../assets/bin/icons.bin")` or relative path checked by Agent A/D!).
  - `static fn draw(canvas: Canvas, symbolId: i32, filled: bool, cx: f32, cy: f32, sizePx: f32, color: i32)`
  - `static fn getPath(symbolId: i32, filled: bool) -> Path` (cached, normalized 0..1!)
  - `static fn count() -> i32`, `static fn nameOf(symbolId: i32) -> String`, `static fn findByName(name: String) -> i32`
  - `object Symbol`: `const` integer IDs (`Symbol.HOME`, `Symbol.SETTINGS`, `Symbol.SEARCH`, `Symbol.ADD`, `Symbol.CHECK`, `Symbol.CLOSE`, `Symbol.MENU`, `Symbol.ARROW_BACK`, ... 180–240 modern rounded icons!).
- `src/gfx/ripple.manda`:
  - `class RippleState`: exact MD3e ripple timing (`75ms / 225ms / 150ms`, `0.3 * maxDim`, `+10dp`), Canvas clip-to-Path draw + **API 33+ AGSL `RuntimeShader` sparkling ripple** (`if api >= 33:`), state layer overlay (`hover 0.08`, `focus/press 0.10`, `drag 0.16`, `disabled 0.38`).
- `src/gfx/effects.manda`:
  - `object RenderEffects`: API 31+ `RenderEffect.createBlurEffect`, shadow/elevation helper, `RenderNode` outline/clip/shadow helper.

### `package kora.text`
- `src/text/span_style.manda`, `rich_text.manda`, `bullet_span.manda`, `layout_cache.manda`:
  - `class SpanSpec`: color, bgColor, bold, italic, underline, strikethrough, sizeSp, letterSpacingEm, baselineShift, fontWeight, roundAxis, linkId.
  - `class RichTextBuilder`: `append(text: String)`, `appendStyled(text: String, spec: SpanSpec)`, `appendLink(text: String, linkId: i32, color: i32)`, `appendBullet(text: String, shapeId: i32, bulletColor: i32, sizeDp: f32)`, `build() -> SpannableStringBuilder`.
  - `class ShapeBulletSpan implements LeadingMarginSpan` (draws ANY `MaterialShapes` polygon bullet next to paragraph — inspired by Compose `Bullet.kt`!).
  - `object TextLayoutCache`: LRU cache of `StaticLayout` keyed by `(text, widthPx, sizeSp, weight, maxLines, color)` for zero-jank scrolling.

## 3. `package kora.layout` (Agent E)
All layout helpers take `ctx: KoraContext` as first param, attach the created node to `ctx.currentParent()`, push parent when running a trailing `body: Runnable` block (with `defer ctx.popParent()`), and return `nodeId: i32`!
- `object KoraLayout`:
  - `static fn box(ctx: KoraContext, padDp: f32 = 0.0f, wDp: f32 = -1.0f, hDp: f32 = -1.0f, body: Runnable = null) -> i32`
  - `static fn column(ctx: KoraContext, gapDp: f32 = 0.0f, padDp: f32 = 0.0f, align: i32 = 0, body: Runnable = null) -> i32`
  - `static fn row(ctx: KoraContext, gapDp: f32 = 0.0f, padDp: f32 = 0.0f, mainAlign: i32 = 0, crossAlign: i32 = 1, body: Runnable = null) -> i32`
  - `static fn flow(ctx: KoraContext, hGapDp: f32 = 8.0f, vGapDp: f32 = 8.0f, padDp: f32 = 0.0f, body: Runnable = null) -> i32`
  - `static fn spacer(ctx: KoraContext, wDp: f32 = 0.0f, hDp: f32 = 0.0f, weight: f32 = 0.0f) -> i32`
  - `static fn vScroll(ctx: KoraContext, body: Runnable = null) -> i32` (API 31+ stretch `EdgeEffect`!)
  - `static fn hScroll(ctx: KoraContext, body: Runnable = null) -> i32`
  - `static fn overlay(ctx: KoraContext, body: Runnable = null) -> i32`
- `interface KeyedAdapter`: `fn count() -> i32`, `fn keyAt(idx: i32) -> i32`, `fn kindAt(idx: i32) -> i32`, `fn createView(ctx: KoraContext, kind: i32) -> i32`, `fn bindView(ctx: KoraContext, nodeId: i32, idx: i32) -> void`
- `object KeyedList`: `static fn create(ctx: KoraContext, adapter: KeyedAdapter, itemGapDp: f32 = 0.0f, padDp: f32 = 0.0f) -> i32` (virtualized recycler!)
- `object KeyedGrid`: `static fn create(ctx: KoraContext, adapter: KeyedAdapter, columns: i32 = 2, hGapDp: f32 = 8.0f, vGapDp: f32 = 8.0f, padDp: f32 = 0.0f, spanLookup: GridSpanLookup = null) -> i32` (supports `GridSpan(cols)` / `FullLine`!)
- `interface GridSpanLookup`: `fn spanAt(idx: i32) -> i32`
- `object KoraPager`: `static fn create(ctx: KoraContext, adapter: KeyedAdapter, horizontal: bool = true, looping: bool = false, snap: bool = true) -> i32`
- `object KoraInsets`: `static fn applySystemInsets(view: View, ctx: KoraContext, targetNodeId: i32) -> void`

## 4. `package kora.host` (Agent E)
- `src/host/standalone.manda`:
  - `abstract class KoraActivity extends Activity`: sets up edge-to-edge (`WindowCompat` pure Android API 31+: `setDecorFitsSystemWindows(false)`, transparent system bars), initializes `KoraContext` + `KoraHostView`, attaches Monet dynamic theme (`DynamicColor.systemScheme`), handles `if api >= 34:` `OnBackAnimationCallback` predictive back, calls `ctx.dispose()` in `onDestroy()`! Subclasses override `fn onCreateUi(ctx: KoraContext) -> i32`.
- `src/host/extera_adapter.manda`:
  - `object KoraExteraAdapter`: strictly optional drop-in bridge! Zero dependencies inside `kora.core`/`kora.md3e`! Provides `createContext(ctx: Context, seedColor: i32, dark: bool) -> KoraContext`, `mountInto(parent: ViewGroup, koraCtx: KoraContext, rootId: i32) -> KoraHostView`, `syncThemeSeed(koraCtx: KoraContext, accentArgb: i32, bgArgb: i32)`, `detachAndDispose(koraCtx: KoraContext)` (100% leak-free reload!).

## 5. `package kora.md3e` (Agents F, G, H)
Keep EVERY component real, interactive, spring-animated (using `ctx.motionScheme`), theme-reactive (`ctx.colors` / `ctx.typeScale`), Material Symbols Rounded (`kora.gfx.Symbol` / `KoraIcons`), and built with pure `NodePool` + `NodeDelegate`!
- **Agent F (`primitives.manda`, `actions.manda`, `selection.manda`, `indicators.manda`)**:
  - `Surface`, `Text`, `RichText`, `Icon`, `Divider`, `Badge`, `Scrim`, `DragHandle`
  - `Button` (XSmall/Small/Medium/Large/XLarge × Filled/Tonal/Elevated/Outlined/Text + press corner morph + ripple!), `IconButton` (XS–XL × Standard/Filled/Tonal/Outlined × Narrow/Default/Wide), `ToggleButton` (shape morph!), `ButtonGroup` (Standard expanding + Connected asymmetric corner morph!), `SplitButton` (XS–XL), `Fab`, `ExtendedFab`, `FabMenu` (spring expandable stack!)
  - `Checkbox` (tri-state animated tick), `RadioButton`, `Switch` (icon + thumb width morph), `Chip` (Assist/Filter/Input/Suggestion + 2026 expressive & rounded people chip!), `Slider`, `RangeSlider` (stateful, stop indicator, gap, thumb morph, value bubble!)
  - `LoadingIndicator`, `ContainedLoadingIndicator` (7-polygon `ShapeMorph` cycle!), `LinearWavyProgress`, `CircularWavyProgress` (determinate + indeterminate + amplitude spring + stop dot + gap!)
- **Agent G (`inputs.manda`, `containers.manda`)**:
  - `TextField`, `OutlinedTextField`, `SecureTextField` (via `HostViewSlot` native `EditText` + animated floating label, indicator line/corner morph, supporting/error text, leading/trailing icons!)
  - `ScrollField` (**2026 Wrapped** wheel picker: finite + infinite looping, 3 sizes S/M/L, spring snap, fling decay, direct tap-to-type via `HostViewSlot` optional input mode, keyboard arrows!)
  - `Card` (Filled/Elevated/Outlined), `ListItem`, `SegmentedListItem` (grouped corner radii + swipe-to-reveal `RevealList` + drag handle `ReorderList`!), `Carousel` (multi-browse keyline sizing + parallax scroll + snap!), `PullToRefresh` (with `ContainedLoadingIndicator`!), `SwipeToDismissBox`
- **Agent H (`navigation.manda`, `overlays.manda`)**:
  - `NavigationBar`, `ShortNavigationBar`, `FloatingNavigationBar` (**2026** floating pill with full active indicator!), `NavigationRail`, `WideNavigationRail`, `TabRow` (Primary/Secondary animated indicator), `FloatingToolbar` (Standard/Vibrant + attached FAB + scroll-hide!), `DockedToolbar`, `AppBar` (Small/Medium/Large flexible collapsing!), `SearchBar` / `SearchView`
  - `ModalBottomSheet` (anchored spring detent + drag + scrim + `RenderEffect` blur), `BottomSheetScaffold`, `AlertDialog`, `Snackbar` / `SnackbarHost`, `KoraMenu` (Standard/Vibrant/Segmented + nested submenu!), `ExposedDropdownMenu`, `Tooltip` (Plain/Rich), `DatePicker`, `TimePicker` (dial + input + **scroll** variant!), `InteractiveScrollbar`

