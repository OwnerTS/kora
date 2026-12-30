# Kora — Material 3 Expressive UI Framework (GrapeLang / GL-26)

Лёгкий, полностью независимый **Material 3 Expressive (MD3e)** UI-фреймворк на **GrapeLang (`GL-26` / `GT-26`, `manda 27d2b4`)** для **Android 12+ (`minSdk = 31`, `targetSdk = 36`)** — с Wasmtime Component Model плагином компилятора (`kora_plugin.wasm v1.1.0`), декларативными `.kora`-шаблонами (45+ виджетов), 212 округлёнными иконками **Material Symbols Rounded**, 35 **Material Shapes**, встроенным шрифтом **Google Sans Flex + Google Sans Cyrillic** и пружинной физикой.

- **Ноль зависимостей:** без Compose Runtime, `SlotTable`, AndroidX, Kotlin, XML, `R.*`, `aapt2`, `apksigner`, R8 и ProGuard.
- **Универсальность:** работает и как standalone APK (`kora_catalog.apk`), и как встраиваемый `.dex` (`kora_embed.dex`) внутри сторонних приложений / плагинов (например, через опциональный `KoraExteraAdapter` в `kora_extera_smoke.dex`).
- **Бордерлесс-стиль 2026 Wrapped:** тональные поверхности без лишних обводок, динамический цвет (API 31–36 + HCT), Oklab-интерполяция цветов, плоские нативные MD3-риплы, мгновенный первый тап IME и сглаженные переходы.

---

## Демо-скриншоты (Android 17, API 37)

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/home_light.png" width="210" alt="Home Light"/><br/><sub><b>Home (Light)</b></sub></td>
    <td align="center"><img src="docs/screenshots/home_dark.png" width="210" alt="Home Dark"/><br/><sub><b>Home (Dark)</b></sub></td>
    <td align="center"><img src="docs/screenshots/chips.png" width="210" alt="Chips"/><br/><sub><b>Chips (все 5 типов)</b></sub></td>
    <td align="center"><img src="docs/screenshots/motion.png" width="210" alt="Motion Lab"/><br/><sub><b>Motion & Shape Morph</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/time_picker.png" width="210" alt="Time Picker"/><br/><sub><b>Time Picker (Scroll)</b></sub></td>
    <td align="center"><img src="docs/screenshots/toolbars.png" width="210" alt="Toolbars"/><br/><sub><b>Floating & Docked Toolbars</b></sub></td>
    <td align="center"><img src="docs/screenshots/theme_sheet.png" width="210" alt="Theme Sheet"/><br/><sub><b>Theme Picker Sheet</b></sub></td>
    <td align="center"><img src="docs/screenshots/adaptive.png" width="210" alt="Adaptive"/><br/><sub><b>Adaptive Layout</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/overflow.png" width="210" alt="Overflow Menu"/><br/><sub><b>Segmented Overflow Menu</b></sub></td>
    <td align="center"><img src="docs/screenshots/carousel.png" width="210" alt="Carousel"/><br/><sub><b>Centered Hero & Multi-Browse</b></sub></td>
    <td align="center"><img src="docs/screenshots/date_picker.png" width="210" alt="Date Picker"/><br/><sub><b>Date Picker + Year Grid</b></sub></td>
    <td align="center"><img src="docs/screenshots/date_dialog.png" width="210" alt="Date Dialog"/><br/><sub><b>Date Picker Dialog</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/examples_settings.png" width="210" alt="Examples Settings"/><br/><sub><b>Settings + Plugin Card</b></sub></td>
    <td align="center"><img src="docs/screenshots/about_plugin.png" width="210" alt="About Kora"/><br/><sub><b>About + Live Wasm Stats</b></sub></td>
    <td align="center"><img src="docs/screenshots/preview_banner.png" width="210" alt="Preview Banner"/><br/><sub><b>@kora_preview (.kora)</b></sub></td>
    <td align="center"><img src="docs/screenshots/preview_signal.png" width="210" alt="Preview Signal"/><br/><sub><b>@kora_preview (SignalBool)</b></sub></td>
  </tr>
</table>

---

## Релизные артефакты (`v1.1.0`)

Собраны на **`manda 27d2b4` / GT-26** с профилями `release` и `release-small`, ART baseline profile, проверкой `manda verify` и подписью **v2 (`0xbeeff00d`) + v3 + v4 `.idsig` ECDSA P-256**. Предыдущий релиз `v1.0.0` доступен в **[Releases](https://github.com/OwnerTS/kora/releases/tag/v1.0.0)**.

| Файл | Размер | Назначение | SHA-256 |
| :--- | ---: | :--- | :--- |
| `kora_plugin.wasm` | `406,905 B` | Wasm Component Model плагин компилятора (`v1.1.0`, ABI `1`, `.kora` DSL 69 виджетов, `KORA001`–`KORA012`, превью, error-boundaries, отчёты) | `4a3ea66d190700a605d7fb205aa92d23c8f4db1416994806cd0a255301b8d79a` |
| `kora_embed.dex` | `1,592,468 B` | Универсальный runtime-DEX фреймворка (`526` классов, без `KoraExteraAdapter`, для `bundle` в APK или плагинов) | `217c10f0cb81dcefaf779aa3b7e5baa180fbace6c7d9dfeb3b3d178b2946efed` |
| `kora_extera_smoke.dex` | `1,595,004 B` | Runtime-DEX с опциональным мостом `kora.host.KoraExteraAdapter` (`529` классов, без лока на exteraGram) | `5763350a8659422ee61adf9138b4c636b75f9ae927b8109f094abea43460de99` |
| `kora_catalog.apk` | `1,403,903 B` | Готовое демо-приложение Kora Material 3 Catalog (`443` класса, 1 DEX, `baseline.prof{,m}`, подпись v2/v3 + v4 `.idsig`, 5 `Preview_*` Activity) | `35fd46e3324bfa100d7dd29970b1b4b6cd37b48f4098842b644024bc69674095` |
| `kora_catalog.apk.idsig` | `17,003 B` | APK Signature Scheme v4 fs-verity Merkle sidecar для `kora_catalog.apk` | `4460fb4709236680448a0d7d0a6e2de66a31a38b87f910ea8f25da9370d1030c` |

---

## Как создать свой проект с Kora (без клонирования репозитория)

Репозиторий Kora **не нужно скачивать целиком** — достаточно установленного тулчейна **GrapeLang (`manda 27d2b4` + `manda-wasm-host`)** и двух файлов из GitHub Releases (`kora_plugin.wasm` + `kora_embed.dex`).

### 1. Создайте проект и скачайте релизные файлы

**Linux / macOS (bash):**
```bash
mkdir -p my-kora-app/src my-kora-app/libs
cd my-kora-app

curl -fsSL -o libs/kora_plugin.wasm \
  https://github.com/OwnerTS/kora/releases/latest/download/kora_plugin.wasm

curl -fsSL -o libs/kora_embed.dex \
  https://github.com/OwnerTS/kora/releases/latest/download/kora_embed.dex
```

**Windows (PowerShell):**
```powershell
New-Item -ItemType Directory -Force my-kora-app\src, my-kora-app\libs | Out-Null
Set-Location my-kora-app

Invoke-WebRequest -OutFile libs\kora_plugin.wasm `
  https://github.com/OwnerTS/kora/releases/latest/download/kora_plugin.wasm

Invoke-WebRequest -OutFile libs\kora_embed.dex `
  https://github.com/OwnerTS/kora/releases/latest/download/kora_embed.dex
```

> Проверить плагин можно командой: `manda plugin inspect libs/kora_plugin.wasm`.

### 2. Настройте `manda.kdl`

Подключите `kora_plugin.wasm` как плагин компилятора и `kora_embed.dex` через `bundle` (тулчейн автоматически подтянет его в compile-time стабы и упакует без дубликатов):

```kdl
project "demo/my-kora-app" version="1.1.0" {
    sources "src"
    bundle "libs/kora_embed.dex"

    plugin "libs/kora_plugin.wasm" {
        abi 1
        phases "map-foreign" "frontend" "check" "lower" "pack"
        attrs "kora_component" "kora_state" "kora_preview" "kora_draw" "kora_measure" "kora_frame_hot" "kora_error_boundary"
        file-exts ".kora"
        options "previews" "preview-exported" "strict-tokens" "strict-ripples" "strict-ime" "error-boundaries" "emit-report" "compose-parity" "minify-kora"
        needs "sdk-read" "manifest-emit" "res-emit"
    }

    app "dev.example.korademo" label="My Kora App" version-code=1 version-name="1.1.0" {
        min-sdk 31
        target-sdk 36
        output "dist/my_kora_app.apk"
    }
}
```

Если вы подключаете Kora как пакет из исходников (`manda.kdl` в корне репозитория объявляет `package "kora/framework"`), используйте каноническую схему GT-26:

```kdl
project "demo/my-kora-app" version="1.1.0" {
    sources "src"
    dep "kora/framework" path="../kora"
    plugin "kora/framework" allow="sdk-read,manifest-emit,res-emit" {
        previews #true
        preview-exported #false
        strict-tokens #true
        strict-ripples #true
        strict-ime #true
        error-boundaries #true
        emit-report #true
    }
}
```

### 3. Напишите декларативный компонент `src/HeroCard.kora`

Плагин транслирует `.kora` в чистый retained-reactive код GL-26 с вложенными `import:`, `defer popParent()`, `Signal*`/`Computed*`, `bindSignal` и нулевыми накладными расходами:

```python
package demo.app

@kora_error_boundary
component HeroCard(title: String):
    state active: bool = true
    state count: i32 = 1
    derived doubled: i32 = count.get() * 2

    Card(variant=filled, corner=24, width=fill):
        Column(gap=10, padding=20, width=fill):
            Row(gap=8, align=spaceBetween, width=fill):
                Row(gap=8):
                    Icon(symbol=Symbol.WAND_STARS, filled=true, role=primary)
                    Text(title, style=headlineSmallEmp, role=onSurface)
                Badge("MD3e", role=primaryContainer)
            Text("Собрано без Compose, AndroidX и XML", style=bodyMedium, role=onSurfaceVariant)
            if active.get():
                LinearWavyProgress(0.68f)
            Switch(checked <=> active, label="Экспрессивный режим")
            Button("Добавить", variant=tonal, size=s, onClick: count.set(count.get() + 1))
```

### 4. Напишите точку входа `src/MainActivity.manda`

Никаких лишних импортов `android.app.Activity` или `android.os.Bundle` для `@kora_preview` не требуется — плагин генерирует `Preview_*` с прямыми ссылками на Android SDK.

```python
package demo.app

import:
    kora:
        core.KoraContext
        host.KoraActivity
        layout: KoraInsets, KoraLayout
        md3e: Button, Md3eStyle

@kora_component
@kora_error_boundary
@kora_preview(name = "Hero Card Preview", dark = false, fontScale = 1.0f, widthDp = 360)
fn HeroPreview() -> i32:
    return HeroCard("Привет, Kora!")

@activity(launcher = true, exported = true, label = "My Kora App")
class MainActivity extends KoraActivity:
    init():
        super()

    @kora_component
    @kora_error_boundary
    override fn onCreateUi(ctx: KoraContext) -> i32:
        val root = KoraLayout.column(ctx, gapDp = 16.0f, padDp = 20.0f)
        ctx.pool.setSize(root, -2.0f, -2.0f)
        ctx.pushParent(root)
        defer ctx.popParent()

        HeroCard("Привет, Kora!")
        Button.create(ctx, "Готово", Button.VARIANT_FILLED, Md3eStyle.SIZE_M)

        if getHostView() != null:
            KoraInsets.applySystemInsets(getHostView(), ctx, root)

        return root
```

> `KoraActivity` — `abstract` базовый класс: он автоматически выставляет `SOFT_INPUT_ADJUST_RESIZE`, оборачивает `onCreateUi` в `KoraContext.setActive(ctx)` + `defer`, приостанавливает/возобновляет `FrameClock` в `onPause`/`onResume`, обновляет конфигурацию в `onConfigurationChanged` и поддерживает API 33 `OnBackInvokedCallback` / API 34+ `OnBackAnimationCallback`.

### 5. Соберите, проверьте и установите APK / AAB

```bash
# Посмотреть сгенерированный GL-26 из .kora
manda plugin expand src/HeroCard.kora --plugin libs/kora_plugin.wasm

# Сборка (GT-26 профили)
manda apk -o dist/my_kora_app.apk                               # dev
manda apk --release -o dist/my_kora_app_release.apk             # release
manda apk --profile release-small -o dist/my_kora_app_small.apk # release-small
manda aab --release -o dist/my_kora_app.aab                     # Android App Bundle (Google Play)

# Проверка подписи v2/v3 (+ v4 .idsig при наличии) и готовности к Play
manda verify dist/my_kora_app_release.apk
manda verify dist/my_kora_app_release.apk --v4-sig dist/my_kora_app_release.apk.idsig

# Установка и запуск
adb install -r dist/my_kora_app.apk
adb shell am start -n dev.example.korademo/demo.app.MainActivity
```

Чтобы открыть сгенерированное превью напрямую (при включённой опции `preview-exported`):
```bash
adb shell am start -n dev.example.korademo/demo.app.Preview_HeroPreview
```

---

## Профили GT-26 (`manda 27d2b4`)

В корневом `manda.kdl` и `catalog/manda.kdl` используются декларативные профили GT-26:

| Профиль / Флаг | Назначение |
| :--- | :--- |
| `--release` (`release`) | Оптимизированная сборка с baseline profile, проверкой подписи и порядком классов запуска |
| `--profile release-small` | Минимальный размер APK / DEX (сбалансированное сжатие и закрытый мир) |
| `--profile embed` | Портативный runtime-DEX (`kora_embed.dex`) для встраивания в сторонние приложения и плагины |
| `--profile usb-fast` | Быстрая итеративная сборка и установка по USB (v4 `.idsig`) |
| `manda verify <apk>` | Проверка подписи v2/v3/v4, stripping protection и Google Play readiness |
| `manda aab` | Генерация подписанного Android App Bundle (`.aab`) для публикации |

> **Важно:** устаревшие флаги `--shrink`, `--minify`, `--opt-size`, `--mapping` и `--allow-unused-imports` удалены/не требуются в GT-26 (`manda 27d2b4`). Используйте `--release` и `--profile release-small`.

---

## Встраивание в сторонний хост / плагин (например, exteraGram)

Скачайте `kora_extera_smoke.dex` вместо `kora_embed.dex` (он включает опциональный `kora.host.KoraExteraAdapter`, не содержащий ссылок на `com.exteragram.*` или `org.telegram.*`):

```python
import:
    kora:
        core.KoraContext
        host.KoraExteraAdapter

val koraCtx = KoraExteraAdapter.createContext(androidCtx, accentArgb, isDark)
val prev = KoraContext.setActive(koraCtx)
val rootId = HeroCard("Внутри хост-приложения")
KoraContext.setActive(prev)

val hostView = KoraExteraAdapter.mountInto(parentViewGroup, koraCtx, rootId)

# При смене темы хоста (обновляет все surface/outline роли и dark-порог HCT tone < 50):
KoraExteraAdapter.syncThemeSeed(koraCtx, newAccentArgb, newBgArgb)
# либо явный режим:
KoraExteraAdapter.syncFromColors(koraCtx, primaryArgb, surfaceArgb, isDark)

# При паузе / возобновлении / закрытии экрана:
KoraExteraAdapter.onPause(koraCtx)
KoraExteraAdapter.onResume(koraCtx)
KoraExteraAdapter.detachAndDispose(koraCtx)
```

---

## Вариант B: Сборка Kora из исходников

```bash
git clone https://github.com/OwnerTS/kora.git
cd kora

# Пересобрать таблицы символов/токенов плагина и сам плагин (нужен rustup target add wasm32-wasip2)
python tools/gen_plugin_tables.py
cd plugin
cargo test
cargo build --target wasm32-wasip2 --release
cp target/wasm32-wasip2/release/kora_plugin.wasm ../dist/kora_plugin.wasm
cd ..

# Запустить тесты и собрать каталог-APK (output="dist/kora_catalog.apk" внутри catalog/)
manda test --fail-on-skip
cd catalog
manda apk --release -o dist/kora_catalog.apk
manda verify dist/kora_catalog.apk
```

Полная проверка и аудит артефактов выполняются скриптами `python tools/verify_all.py` и `python tools/audit_outputs.py`.

---

## Возможности `kora_plugin.wasm` (`v1.1.0`)

| Фаза | Что делает |
| :--- | :--- |
| `map-foreign` | Транслирует `.kora`-шаблоны (45+ виджетов, `if`/`elif`/`else`, `for`, `when`, `val`/`var`/`derived`, `onClick:`/`onChange:`, `<=>`, слоты) в `manda fmt`-чистый GL-26 с вложенными `import:`, `defer popParent()`, точными source maps, `bindSignal` и `ComputedF32`/`ComputedI32` |
| `frontend` | Генерирует `__kora_<mod>_components`/`_previews` и `Preview_<Fn>` Activity (поддержка `dark`, `fontScale`, `seed`, `widthDp`, `heightDp`, `device` + обёртка `ErrorBoundary.runSafe`, проверка SDK через `sdk-read`) |
| `check` | Статическая проверка `KORA001`–`KORA012` с Levenshtein fuzzy quick-fix для неизвестных символов, ролей, стилей, виджетов и пропов |
| `lower` | Типобезопасные гарды `@kora_error_boundary` (`bool->false`, `f32->0.0f`, `i64->0`, `i32->-1`, `void->return`) и счётчики `__kora_<mod>_lowered`/`_states`/`_draw`/`_measure`/`_hot` |
| `pack` | Генерирует `values/kora_preview_*.kdl`, `values/kora_report_*.kdl` (при `emit-report`), `assets/kora_build_report.kdl`, `meta-data` и `<activity>`-записи (с `exported=#false` по умолчанию без `preview-exported`) |

**Атрибуты:** `@kora_component`, `@kora_state`, `@kora_preview(name=..., dark=..., fontScale=..., seed=..., widthDp=..., heightDp=..., device=...)`, `@kora_draw`, `@kora_measure`, `@kora_frame_hot`, `@kora_error_boundary`.

**Диагностики (`KORA001`–`KORA012`):**
- `KORA001` (error) — мутация сигнала (`set`/`toggle`/`setValue`) внутри `@kora_draw` / `@kora_measure`.
- `KORA002` (error + quick-fix) — `@kora_preview` без `@kora_component` или с обязательными параметрами.
- `KORA003` (warning + quick-fix) — устаревшие MD2-иконки (`Icons.Default.*`) или неизвестные `Symbol.*`.
- `KORA004` (warning) — API 33/34 импорты (`RuntimeShader`, `OnBackAnimationCallback`) без гарда при `minSdk = 31` или выключенный `error-boundaries`.
- `KORA005` (warning) — блокирующие/GC/лог-вызовы (`sleep`, `File`, `HttpURLConnection`, `System.gc`, `Log.d`) в `@kora_frame_hot`.
- `KORA006` (error) — прямой вызов `@kora_component` из не-компонентной функции.
- `KORA007` (warning) — аллокации/churn (`Paint`, `Path`, `RectF`, градиенты, `Typeface.create`, `Bitmap.createBitmap`, `BitmapFactory`, `saveLayer`, `Matrix`, `StringBuilder`, `split`, `toLowerCase`) на 120Hz-пути.
- `KORA008` (warning) — избыточное использование риплов (активируется через `strict-ripples`).
- `KORA009` (warning) — потенциальные ошибки IME/фокуса (активируется через `strict-ime`, например сырой `SHOW_IMPLICIT` вместо `KoraHostView.requestImeForView`).
- `KORA010` (error/warning + quick-fix) — несбалансированный `pushParent`/`beginMount` без `defer`.
- `KORA011` (warning + quick-fix) — жёстко закодированные `0xFF...`-цвета под `strict-tokens` с подсказкой ближайшего токена.
- `KORA012` (warning) — устаревшие Android / Kora API.

**Опции `PluginUseSpec`:**
- `previews` — генерация `Preview_*` Activity.
- `preview-exported` — экспорт `Preview_*` Activity (`#false` по умолчанию для безопасности).
- `strict-tokens` — проверка токенов и `0xFF...`-литералов (включён по умолчанию).
- `strict-ripples` — контроль избыточных/двойных риплов по MD3-правилам.
- `strict-ime` — проверка корректной работы с `KoraHostView.requestImeForView` и фокусом.
- `error-boundaries` — генерация `@kora_error_boundary`-гардов.
- `emit-report` — генерация `values/kora_report_*.kdl`, `kora.module.*` meta-data и `assets/kora_build_report.kdl`.
- `compose-parity` — дополнительные проверки паритета с Compose Material 3 Expressive.
- `minify-kora` — отключение отладочных отчётов и компактная генерация.

---

## Структура репозитория

```text
kora/
├── src/                # Ядро фреймворка (60 .manda-файлов)
│   ├── core/           # NodePool, BoundsConst, KoraContext, KoraHostView, FrameClock, GestureArena, KoraHaptics, Signal*/Computed*
│   ├── tokens/         # ColorScheme, ColorArgb (Oklab), DynamicColor, HCT, TypeScale, MD3e-токены
│   ├── gfx/            # packed_assets, 212 Material Symbols Rounded, 35 Material Shapes, CornerMorph, flat RippleState, Google Sans Flex/Cyr
│   ├── motion/         # MotionScheme, SpringBank, Easing, DecayMath/FlingController, NavTransitions, Transitions
│   ├── text/           # TextLayoutCache (LTR/RTL), RichText, ShapeBulletSpan, аннотации
│   ├── layout/         # Flex, Flow, Scroll, Pager, KeyedList, KeyedGrid, AnimatedVisibility/Crossfade/AnimatedContent, KoraInsets
│   ├── adaptive/       # WindowSizeClass, Posture/WindowAdaptiveInfo, NavigationSuiteScaffold, ListDetail/Supporting/ThreePaneScaffold
│   ├── md3e/           # Все MD3e-компоненты (primitives, actions, selection, indicators, inputs, containers, navigation, overlays, extras)
│   └── host/           # abstract KoraActivity и опциональный KoraExteraAdapter
├── catalog/            # Kora Material 3 Catalog APK + .kora-компоненты (dist/ внутри catalog/)
├── plugin/             # Модульные исходники Rust Wasm Component Model плагина v1.1.0 (kora_plugin.wasm)
├── assets/             # Бинарные паки иконок/форм и подмножества шрифтов (OFL.txt)
├── tests/              # Модульные тесты ядра, сигналов, токенов и физики
├── tools/              # Скрипты генерации таблиц плагина/токенов/иконок и аудита (gen_plugin_tables.py, verify_all.py, audit_outputs.py)
└── docs/screenshots/   # Скриншоты для README
```

## Шрифты и лицензии

Встроенные подмножества шрифтов `GoogleSansFlex-Sub.ttf` и `GoogleSans-CyrSub.ttf` распространяются под **SIL Open Font License 1.1** — полный текст лицензии находится в [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt).
