# Kora — Material 3 Expressive UI Framework (GrapeLang / GL-26)

Лёгкий, полностью независимый **Material 3 Expressive (MD3e)** UI-фреймворк на **GrapeLang (`GL-26`)** для **Android 12+ (`minSdk = 31`, `targetSdk = 36`)** — с Wasmtime Component Model плагином компилятора (`kora_plugin.wasm`), декларативными `.kora`-шаблонами, 212 округлёнными иконками **Material Symbols Rounded**, 35 **Material Shapes**, встроенным шрифтом **Google Sans Flex + Google Sans Cyrillic** и пружинной физикой.

- **Ноль зависимостей:** без Compose Runtime, `SlotTable`, AndroidX, Kotlin, XML, `R.*`, `aapt2`, `apksigner`, R8 и ProGuard.
- **Универсальность:** работает и как standalone APK (`kora_catalog.apk`), и как встраиваемый `.dex` (`kora_embed.dex`) внутри сторонних приложений / плагинов (например, через опциональный `KoraExteraAdapter` в `kora_extera_smoke.dex`).
- **Бордерлесс-стиль 2026 Wrapped:** тональные поверхности без лишних обводок, динамический цвет (API 31–36 + HCT), акцентированная типографика и сглаженные переходы.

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

## Релизные артефакты (`v1.0.0`)

Готовые бинарники лежат в разделе **[Releases](https://github.com/OwnerTS/kora/releases/tag/v1.0.0)**:

| Файл | Размер | Назначение | SHA-256 |
| :--- | ---: | :--- | :--- |
| [`kora_plugin.wasm`](https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_plugin.wasm) | `202,242 B` | Wasm Component Model плагин компилятора (ABI `1`, `.kora` DSL, `KORA001`–`KORA007`, превью, error-boundaries, отчёты) | `2fe0c1f816c7b1fd3d368d265761cffa63ba1dd866a451e4c0c697e8cb702804` |
| [`kora_embed.dex`](https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_embed.dex) | `1,417,620 B` | Универсальный runtime-DEX фреймворка (`469` классов, без `KoraExteraAdapter`, для `bundle` в APK или плагинов) | `e9d935a30bd89845b3553b8aef7571540a39e6f68a49c1b9d45c869723a32740` |
| [`kora_extera_smoke.dex`](https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_extera_smoke.dex) | `1,418,564 B` | Runtime-DEX с опциональным мостом `kora.host.KoraExteraAdapter` (`470` классов, без лока на exteraGram) | `5c4d952c305b94ce22bff5a3fa696368dc372b104e4ec655efd75c5625e117b3` |
| [`kora_catalog.apk`](https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_catalog.apk) | `1,565,023 B` | Готовое демо-приложение Kora Material 3 Catalog (1 DEX, `589` классов, подпись v2 ECDSA P-256, 5 `Preview_*` Activity) | `e2f370a772af070b9c1d0584a10852d5568f7a933f6d5e52a85e1184b62add25` |

---

## Как создать свой проект с Kora (без клонирования репозитория)

Репозиторий Kora **не нужно скачивать целиком** — достаточно установленного тулчейна **GrapeLang (`manda` + `manda-wasm-host`)** и двух файлов из GitHub Releases (`kora_plugin.wasm` + `kora_embed.dex`).

### 1. Создайте проект и скачайте релизные файлы

**Linux / macOS (bash):**
```bash
mkdir -p my-kora-app/src my-kora-app/libs
cd my-kora-app

curl -fsSL -o libs/kora_plugin.wasm \
  https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_plugin.wasm

curl -fsSL -o libs/kora_embed.dex \
  https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_embed.dex
```

**Windows (PowerShell):**
```powershell
New-Item -ItemType Directory -Force my-kora-app\src, my-kora-app\libs | Out-Null
Set-Location my-kora-app

Invoke-WebRequest -OutFile libs\kora_plugin.wasm `
  https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_plugin.wasm

Invoke-WebRequest -OutFile libs\kora_embed.dex `
  https://github.com/OwnerTS/kora/releases/download/v1.0.0/kora_embed.dex
```

> Можно заменить `v1.0.0` на `latest/download`, чтобы всегда тянуть свежий релиз. Проверить плагин можно командой: `manda plugin inspect libs/kora_plugin.wasm`.

### 2. Настройте `manda.kdl`

Подключите `kora_plugin.wasm` как плагин компилятора и `kora_embed.dex` через `bundle` (тулчейн автоматически подтянет его в compile-time стабы и упакует как `classes2.dex` без дубликатов):

```kdl
project "demo/my-kora-app" version="1.0.0" {
    sources "src"
    bundle "libs/kora_embed.dex"

    plugin "libs/kora_plugin.wasm" {
        abi 1
        phases "map-foreign" "frontend" "check" "lower" "pack"
        attrs "kora_component" "kora_state" "kora_preview" "kora_draw" "kora_measure" "kora_frame_hot" "kora_error_boundary"
        file-exts ".kora"
        options "previews" "strict-tokens" "error-boundaries"
        needs "sdk-read" "manifest-emit" "res-emit"
    }

    app "dev.example.korademo" label="My Kora App" version-code=1 version-name="1.0.0" {
        min-sdk 31
        target-sdk 36
        output "dist/my_kora_app.apk"
    }
}
```

### 3. Напишите декларативный компонент `src/HeroCard.kora`

Плагин сам транслирует `.kora` в чистый retained-reactive код GL-26 с вложенными `import:`, `SignalBool` и нулевыми накладными расходами:

```python
package demo.app

@kora_error_boundary
component HeroCard(title: String):
    state active: bool = true
    Card(variant=filled, corner=24, width=fill):
        Column(gap=10, padding=20, width=fill):
            Row(gap=8, align=spaceBetween, width=fill):
                Row(gap=8):
                    Icon(symbol=Symbol.WAND_STARS, filled=true, role=primary)
                    Text(title, style=headlineSmallEmp, role=onSurface)
                Badge("MD3e", role=primaryContainer)
            Text("Собрано без Compose, AndroidX и XML", style=bodyMedium, role=onSurfaceVariant)
            LinearWavyProgress(0.68f)
            Switch(checked=active.get(), label="Экспрессивный режим")
```

### 4. Напишите точку входа `src/MainActivity.manda`

> Импорты `android.app.Activity` и `android.os.Bundle` нужны, если вы используете `@kora_preview` (плагин генерирует отдельные launchable `Preview_*` Activity).

```python
package demo.app

import:
    android:
        app.Activity
        os.Bundle
    kora:
        core.KoraContext
        host.KoraActivity
        layout: KoraInsets, KoraLayout
        md3e: Button, Md3eStyle

@kora_component
@kora_error_boundary
@kora_preview(name = "Hero Card Preview")
fn HeroPreview() -> i32:
    return HeroCard("Привет, Kora!")

@activity(launcher = true, exported = true, label = "My Kora App")
class MainActivity extends KoraActivity:
    init():
        super()

    @kora_component
    @kora_error_boundary
    override fn onCreateUi(ctx: KoraContext) -> i32:
        val prev = KoraContext.setActive(ctx)
        defer KoraContext.setActive(prev)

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

### 5. Соберите и установите APK

```bash
manda plugin expand src/HeroCard.kora --plugin libs/kora_plugin.wasm   # посмотреть сгенерированный GL-26
manda apk --no-incremental --allow-unused-imports -o dist/my_kora_app.apk
adb install -r dist/my_kora_app.apk
adb shell am start -n dev.example.korademo/demo.app.MainActivity
```

Чтобы открыть сгенерированное превью напрямую:
```bash
adb shell am start -n dev.example.korademo/demo.app.Preview_HeroPreview
```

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

# При смене темы хоста:
KoraExteraAdapter.syncThemeSeed(koraCtx, newAccentArgb, newBgArgb)

# При закрытии экрана / выгрузке плагина:
KoraExteraAdapter.detachAndDispose(koraCtx)
```

---

## Вариант B: Сборка Kora из исходников

Если вы хотите править сам фреймворк, собирать всё в один DEX или модифицировать Wasm-плагин:

```bash
git clone https://github.com/OwnerTS/kora.git
cd kora

# Пересобрать плагин компилятора (нужен rustup target add wasm32-wasip2)
cd plugin
cargo test
cargo build --target wasm32-wasip2 --release
cp target/wasm32-wasip2/release/kora_plugin.wasm ../dist/kora_plugin.wasm
cd ..

# Собрать каталог-APK
cd catalog
manda apk -o ../dist/kora_catalog.apk
```

Для подключения клонированного Kora в свой проект одним DEX укажите `sources "src" "vendor/kora/src"` в `manda.kdl` (при необходимости исключите `vendor/kora/src/host/extera_adapter.manda`).

> **Важно:** при сборке проектов с Kora не передавайте `--shrink` / `--minify` / `--opt-size`. Начиная с `v1.0.0`, `Preview_*` использует `android.os.Bundle` напрямую — отдельные неиспользуемые импорты `Activity`/`Bundle` и `--allow-unused-imports` больше не нужны.

---

## Возможности `kora_plugin.wasm` (`v1.0.0`)

| Фаза | Что делает |
| :--- | :--- |
| `map-foreign` | Транслирует `.kora`-шаблоны в GL-26 с вложенными `import:`, source maps, null-guard для `KoraContext.active()` и авто-биндингом `Switch.bindSignal` |
| `frontend` | Генерирует `__kora_<mod>_components`/`_previews` и launchable-классы `Preview_<Fn>` Activity (проверяет SDK через `sdk-read`) |
| `check` | Статическая проверка `KORA001`–`KORA007` + LSP quick-fix для `KORA002` |
| `lower` | Безопасные гарды `@kora_error_boundary` (`wrap_fn_body`) и счётчики `__kora_<mod>_lowered`/`_states`/`_draw`/`_measure`/`_hot` |
| `pack` | Генерирует `values/kora_preview_*.kdl`, `values/kora_report_*.kdl`, `meta-data` и `<activity>`-записи в манифест |

**Атрибуты:** `@kora_component`, `@kora_state`, `@kora_preview(name = "...")`, `@kora_draw`, `@kora_measure`, `@kora_frame_hot`, `@kora_error_boundary`.

**Диагностики:**
- `KORA001` (error) — мутация сигнала (`set`/`toggle`/`setValue`) внутри `@kora_draw` / `@kora_measure`.
- `KORA002` (error + quick-fix) — `@kora_preview` без `@kora_component` или с обязательными параметрами.
- `KORA003` (warning) — устаревшие MD2-иконки (`Icons.Default.*`) или неизвестные `Symbol.*`.
- `KORA004` (warning) — API 33/34 импорты (`RuntimeShader`, `OnBackAnimationCallback`) без гарда при `minSdk = 31` или выключенный `error-boundaries`.
- `KORA005` (warning) — блокирующие/GC/лог-вызовы (`sleep`, `File`, `HttpURLConnection`, `System.gc`, `Log.d`) в `@kora_frame_hot`.
- `KORA006` (error) — прямой вызов `@kora_component` из не-компонентной функции.
- `KORA007` (warning) — аллокации/churn (`Paint`, `Path`, `RectF`, градиенты, `Typeface.create`, `Bitmap.createBitmap`, `split`, `toLowerCase` и др.) на 120Hz-пути (`@kora_draw`/`@kora_measure`/`@kora_frame_hot`).

**Виджеты `.kora` DSL:** `Column`, `Row`, `Box`, `Surface`, `Card`, `Text`, `Icon`, `Button`, `Chip`, `Switch`, `Divider`, `Badge`, `Spacer`, `LinearWavyProgress`, `LoadingIndicator` + локальные `state name: i32|f32|bool|String|Object = expr`.

**Опции:** `previews`, `strict-tokens` (включён по умолчанию), `error-boundaries`.

---

## Структура репозитория

```text
kora/
├── src/                # Ядро фреймворка (60 .manda-файлов)
│   ├── core/           # NodePool, KoraContext, KoraHostView, FrameClock, GestureArena, Signal*
│   ├── tokens/         # ColorScheme, DynamicColor, HCT, TypeScale, 132 таблицы MD3e-токенов
│   ├── gfx/            # 212 Material Symbols Rounded, 35 Material Shapes, AGSL Ripple, Google Sans Flex/Cyr
│   ├── motion/         # MotionScheme, SpringBank, CornerMorph, ShapeMorph, NavTransitions
│   ├── text/           # TextLayoutCache, RichText, аннотации
│   ├── layout/         # Flex, Flow, Scroll, Pager, KeyedList, KeyedGrid, AnimatedVisibility, Insets
│   ├── adaptive/       # WindowAdaptiveInfo, ListDetailPaneScaffold, NavigationSuiteScaffold
│   ├── md3e/           # Все MD3e-компоненты (actions, selection, inputs, containers, navigation, overlays, indicators, primitives, extras)
│   └── host/           # Standalone KoraActivity и опциональный KoraExteraAdapter
├── catalog/            # Kora Material 3 Catalog APK + .kora-компоненты
├── plugin/             # Исходники Rust Wasm Component Model плагина (kora_plugin.wasm)
├── assets/             # Бинарные паки иконок/форм и подмножества шрифтов (OFL.txt)
├── tests/              # Модульные тесты ядра, токенов и физики
├── tools/              # Скрипты генерации токенов/иконок/ассетов и аудита артефактов
└── docs/screenshots/   # Скриншоты для README
```

## Шрифты и лицензии

Встроенные подмножества шрифтов `GoogleSansFlex-Sub.ttf` и `GoogleSans-CyrSub.ttf` распространяются под **SIL Open Font License 1.1** — полный текст лицензии находится в [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt).
