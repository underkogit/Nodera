# Карта проекта Nodera

Ручной документ для быстрого входа ИИ и человека. Обновляй при добавлении/переименовании файлов, портов нод и публичного API.

Срез: 2026-12-06, `cargo test` — 151 тест проходит, ещё 3 бенчмарка помечены `#[ignore]`.

## Что это

Редактор нодовых графов на Rust (egui/eframe). Логика нод пишется на Luau (`mlua`, `luau` + `vendored`, песочница включена). Скрипты лежат в `nodes/<категория>/*.luau` (каталоги `input`, `math`, `utility`, `output`, `file`, `bytes`, `text` — скан рекурсивный) и подхватываются на лету. Проекты сохраняются в `*.nodera`. Весь интерфейс — только английский, строки берутся из `locales/en.yml` через `rust-i18n`.

## Как читать проект (экономия токенов)

- Токены файла = байты / 4, см. колонку ниже: решай по ней, читать целиком или диапазоном.
- Файл → строку: `read_range mode=lines start=N end=M`.
- Структура без чтения тела: `read_range mode=outline`.
- Поиск символа: `read_range mode=symbol`.
- Тесты живут в `mod tests` в конце модуля — для правок логики их читать не нужно.

## Стек и сборка

- Rust 2024, toolchain `stable-x86_64-pc-windows-msvc` (`rust-toolchain.toml`).
- Зависимости: `eframe`/`egui` 0.38, `arboard` 3.7, `mlua` 0.12.3 (`luau`, `vendored`), `image` 0.25 (png, jpeg), `rayon` 1.12, `rfd` 0.17, `rust-i18n` 4.0 (`log-miss-tr`), `log` 0.4, `regex` 1.13, `ureq` 3.5. Сеть не нужна: всё уже в локальном кэше cargo, сборка идёт с `--offline`.
- `arboard` нужен из-за `clipboard_shortcuts: false`: `egui-winit` больше не переводит `Ctrl+C/X/V` в `Event::Copy`/`Cut`/`Paste`, поэтому строки ввода получают их обратно от `app::forward_to_text_edit`, а текст из системного буфера читает `app::system_text`.
- `log` нужен только потому, что `log-miss-tr` логирует отсутствующий ключ через крейт `log`; подписчика нет, сообщение уходит в никуда.
- Каталог сборки: `.build` (в `.gitignore`), релиз — `lto`, `strip`, `codegen-units = 1`.
- `cargo test --offline` — 177 тестов (граф и порты, элементы, движок Luau и его модули, холст, история, проект, окно приложения, диалоги). Три бенчмарка `#[ignore]`: `canvas::transform::zoom_text_cost`, `canvas::tests::zoom_frame_cost`, `canvas::textures::bytes_memo_cost` — `cargo test --offline -- <имя> --ignored --nocapture`.
- `cargo run` — окно 1280x800; скрипты читаются из `nodes` относительно текущего каталога запуска.

## Файлы

Верхний уровень — точка входа и приложение, `src/ui/` — весь интерфейс, `src/canvas/` — холст, `src/luau/` — движок Luau по частям.

| Файл | Строк | ~Токенов | Назначение |
| --- | --- | --- | --- |
| `src/main.rs` | 370 | 2.6k | Точка входа: объявление модулей, `rust_i18n::i18n!("locales")`, `eframe::run_native` с `clipboard_shortcuts: false`, тесты кадра приложения. |
| `src/i18n.rs` | 5 | <0.1k | Язык: `LOCALE = "en"`, `install()` → `set_locale`. |
| `src/app.rs` | 304 | 1.6k | `NoderaApp`: состояние окна, `Action`, открытие/закрытие/сохранение проекта, горячие клавиши (буфер нодами и трансляция `Ctrl+C/X/V` в строки ввода), каркас кадра. |
| `src/history.rs` | 102 | 0.6k | Отмена/возврат: стек снимков проекта (строки), лимит 128 шагов. |
| `src/ui/mod.rs` | 5 | <0.1k | Список подмодулей интерфейса. |
| `src/ui/widgets.rs` | 152 | 1.2k | Кнопки: `button` (hover/press), индикатор режима `status`, пункт меню `action`, триггер `menu_button`. Кегль 16, кнопка 64×28, пункт меню 240×26. |
| `src/ui/fonts.rs` | 22 | 0.2k | Шрифт интерфейса: Windows-шрифт (`Segoe UI`, затем `Tahoma`, `Arial`) ставится основным пропорциональным; если файла нет — остаётся штатный `Ubuntu-Light`. |
| `src/ui/top/mod.rs` | 11 | <0.1k | Верхняя панель: строка с меню. |
| `src/ui/top/file.rs` | 46 | 0.3k | Меню `File`: Open/Close/Save/Save As/Undo/Redo/Exit. |
| `src/ui/top/view.rs` | 31 | 0.2k | Меню `View`: консоль и две отдельные привязки к сетке (позиция, размер). |
| `src/ui/bottom/mod.rs` | 18 | 0.2k | Нижняя панель: строка транспорта и индикатор хода прохода. |
| `src/ui/bottom/play.rs` | 10 | 0.1k | Кнопка Play (моментальная): сброс значений и проход по нодам. |
| `src/ui/bottom/stop.rs` | 10 | 0.1k | Кнопка Stop (моментальная): снимает проход, значения остаются. |
| `src/ui/bottom/status.rs` | 28 | 0.2k | Индикатор: `running N/M` во время прохода, иначе `idle`; рядом время прохода в мс. |
| `src/ui/windows/mod.rs` | 1 | <0.1k | Список окон. |
| `src/ui/windows/console.rs` | 54 | 0.4k | Окно `Console`: список логов, «Clear», счётчик строк. |
| `src/ui/dialog/mod.rs` | 81 | 0.6k | Нативные диалоги файлов (`rfd`): проект, исходник, цель записи, `project_directory`, `with_extension`. |
| `src/canvas/mod.rs` | 2624 | 13k | `CVanvas`: сборка холста, поля ввода и комбобокс `select`, кнопка `?` со справкой ноды, проход/стоп/закрытие проекта, снимки с полями и отмена, буфер обмена нодами, тесты кадра и бенчмарк кадра с зумом. |
| `src/canvas/state.rs` | 341 | 2.2k | Состояние UI: проход и его таймер, зум с якорем под курсором, пан, `DragMode`, выделение (список), меню, фильтр, буфер обмена нодами. |
| `src/canvas/input.rs` | 482 | 3.5k | Интеракция: hover (порт важнее ручки), рамка выделения, массовое перемещение, восемь ручек размера, связи, удаление, ПКМ-меню с копированием и вставкой, запуск исходника, снимки для истории, зум колесом. |
| `src/canvas/draw.rs` | 476 | 3.2k | Отрисовка: сетка, оси, связи (вне экрана пропускаются), ноды с ручками, портами поверх ручек, типом порта рядом с именем и временем, `help_rect` — кнопка `?` в правом верхнем углу заголовка, рамка выделения, текст через `TextStyle`, сообщения, readout. |
| `src/canvas/widgets.rs` | 277 | 1.9k | Раскладка и отрисовка тела ноды: `layout` даёт прямоугольники элементов, рисование и поля ввода берут одну раскладку; текст центрируется в своей строке; `select` получает подложку, текст и треугольник рисует `canvas/mod.rs`; картинка из пути или из байтов (вне области отсечения не запрашивается). |
| `src/canvas/textures.rs` | 322 | 2.3k | Кэш текстур: резолв, фоновый декод PNG/JPEG в `rayon` (по пути и по байтам), лимиты, переиспользование по mtime, полная очистка при закрытии проекта. |
| `src/canvas/palette.rs` | 47 | 0.3k | UI палитры: фильтр и категории; используется ПКМ-меню и кнопкой `+ node`. |
| `src/canvas/theme.rs` | 74 | 0.5k | Единые цвета, кегли и геометрия холста (включая `TEXT_TYPE`, `PORT_TYPE_GAP` и `HELP_*`): их берут `draw`, `widgets` и поля ввода, поэтому текст и коробки не расходятся. |
| `src/canvas/transform.rs` | 500 | 3.7k | Мировые ↔ экранные координаты (ось Y вверх), `length`, `bounds_rect`; `text_style` даёт кегль ровно `размер * зум`; `TextRaster` держит растровые размеры глифов и бюджет растрирования на кадр, текст рисуется масштабированной сеткой текста. |
| `src/graph.rs` | 856 | 6.3k | Чистые данные графа: ноды, порты (`Port` — имя и необязательный тип), связи, восемь ручек размера, hit-testing, геометрия безье. Luau и UI не знает. |
| `src/nodes.rs` | 188 | 1.4k | Реестр типов нод: `KindId`, спеки (порты с типами и `help`), upsert/удаление, синхронизация инстансов с типами. |
| `src/elements.rs` | 523 | 3.4k | Схема элементов ноды: разбор из Luau, источник картинки (путь или байты), цвета, высота в мировых единицах, `select` с вариантами. Про egui не знает. |
| `src/luau.rs` | 935 | 7.0k | Ядро движка Luau: `LuauEngine`, скан `nodes/`, hot reload, топопорядок, песочница, бюджет, `fields` (с доступом и восстановлением), время ноды, логи, `ui`-элементы, `clear`. |
| `src/luau/value.rs` | 43 | 0.3k | `Value` — значение на проводе (`Nil`/`Bool`/`Number`/`Text`/`Bytes`) и переходы в Lua и обратно. |
| `src/luau/bytes.rs` | 96 | 0.7k | `Bytes` — массив байтов как userdata Luau: метаметоды `__len`, `__index` (номер → байт, `size`/`count`/`len` → длина), `__tostring`. |
| `src/luau/script.rs` | 158 | 1.0k | Загрузка скрипта: `Stamp` (mtime+размер), `Script` (`init`/`evaluate`/`ui`), `load_script` с разбором портов (`ports`) и `help`, обход каталога `nodes/` с абсолютными путями. |
| `src/luau/api.rs` | 128 | 0.9k | Lua-глобали: `print` → логи и таблица `nodera` (`read_file`, `read_bytes`, `write_file`, `file_exists`, `bytes`, `decode`). |
| `src/luau/decode.rs` | 161 | 1.1k | Байты → текст: `decode` понимает `Auto (BOM)`, `UTF-8`, `UTF-16 LE/BE`, `Windows-1251`, `CP866`, `Latin-1`, `ASCII`; таблицы кодовых страниц, BOM, lossy-замена. |
| `src/luau/io.rs` | 140 | 1.0k | **IO — чтение/запись файла**: `resolve_path` (абсолютный как есть, относительный от текущего каталога), `read_file`, `read_bytes`, `write_file`, лимит 8 МБ. |
| `src/luau/graph.rs` | 148 | 1.0k | Мост к графу: топологический порядок `evaluation_order`, разбор возврата `evaluate` (`outputs_from`). |
| `locales/en.yml` | 69 | 0.5k | Английский каталог строк, вложенные ключи. |
| `nodes/README.md` | 198 | 3.4k | Контракт нод на Luau: поля (включая `help`), типы портов, `fields`, типы элементов (включая `select`), файловый API, массив байтов, `nodera.bytes`/`decode`, консоль. |
| `nodes/<категория>/*.luau` | 10-130 | <0.2k | 51 скрипт-нода в подкаталогах `input`/`math`/`utility`/`output`/`file`/`bytes`/`text`/`array`/`regex`/`http`. У всех портов проставлен тип. |
| `nodes/assets/logo.png` | — | — | Демо-картинка 128×128 для `preview.luau`. |

Итого `src` ≈ 8.0k строк, ≈ 59k токенов.

## API по модулям (имя:строка)

### `src/main.rs`
Объявления модулей:1-10, `rust_i18n::i18n!("locales", fallback = "en")`:12 (строго в корне крейта — макрос `t!` ищет `_rust_i18n_t` только там), `main`:16 (`i18n::install`, `run_native`). Тесты: 30+ (`app`:33, `texts`:45, `run`:56 — два прохода кадра, иначе окна ещё не нарисованы).

### `src/app.rs`
`WINDOW_BG`:9, горячие клавиши `SAVE`/`SAVE_AS`/`OPEN`/`CLOSE`/`UNDO`/`REDO`/`REDO_ALT`/`COPY`/`CUT`/`PASTE`/`SELECT_ALL`:11-36, `Action`:38 (Open/Close/Save/SaveAs/Undo/Redo/ToggleConsole/ToggleSnapPosition/ToggleSnapSize/Exit), `forward_to_text_edit`:51 (когда фокус в строке ввода — кладёт в `input.events` те `Event::Copy`/`Cut`/`Paste`, которые `egui-winit` больше не присылает сам), `system_text`:73 (текст из системного буфера через `arboard`), `NoderaApp`:78 (canvas, project, console, centered, closing), `new`:87 (`ui::fonts::install`:88; `round_text_to_pixels` больше не выключается — текст снова ложится на физическую сетку пикселей и не мылится), `headless`:100 (только тесты), `can_undo`/`can_redo`:110/114, `perform`:118 (диспетчер `Action`), `open`:141 (нативный диалог → `load`), `close`:147 (закрыть проект: `canvas.close` + `project = None`), `save`:156 (путь проекта или диалог), `save_as`:173, `load`:181, `shortcuts`:193 (`consume_shortcut`, сначала Shift-варианты; `Ctrl+C/X/V` уходят в буфер нодами, а при фокусе в строке ввода — в саму строку), `draw`:259 (панели + окно консоли после них), `logic`:280 (центрирование окна, закрытие, шорткаты), `ui`:296, `clear_color`:300. Тесты: `a_focused_text_edit_receives_the_clipboard_events`.

### `src/history.rs`
`LIMIT`:1 (128), `History`:4, `new`:10, `record`:14 (пустой шаг не пишется), `undo`:30, `redo`:36, `can_undo`/`can_redo`:42/46. Снимок — строка формата проекта, поэтому история не знает про граф.

### `src/i18n.rs`
`LOCALE`:1, `install`:3.

### `src/ui/widgets.rs`
Константы:3-15 (кнопка 64×28, радиус 3, шрифт 16, пункт меню 240×26, точка 8 px), `button`:19 (своя отрисовка: обычный фон / `BUTTON_BG_HOVER` при наведении / `BUTTON_BG_PRESSED`, пока кнопка удерживается), `status`:53 (точка индикатора + подпись), `action`:62 (пункт меню: подпись слева, подсказка клавиш справа, подсветка только при наведении), `galley`:101, `menu_button`:108 (статичный триггер через `MenuButton::from_button`).

### `src/ui/fonts.rs`
`CANDIDATES`:1 (`segoeui.ttf` → `tahoma.ttf` → `arial.ttf`), `NAME`:6, `install`:10 — читает первый найденный файл и вешает его на `FontFamily::Proportional` с `FontPriority::Highest`; без файла ничего не меняет. Вызывается из `NoderaApp::new` (`app.rs:53`).

### `src/ui/top/*`, `src/ui/bottom/*`, `src/ui/windows/*`
`top::bar`:7, `top::file::menu`:7 (Open/Close/Save/Save As/Undo/Redo/Exit), `top::view::menu`:6 (консоль + две привязки к сетке), `bottom::bar`:7 (Play/Stop + `status::indicator`), `bottom::play::button`:6, `bottom::stop::button`:6, `bottom::status::indicator`:10 (точка и подпись по `CanvasState::run` плюс `CanvasState::elapsed_ms`), `console::show`:6. Каждая кнопка и каждый пункт меню — отдельный файл; все они ходят в `NoderaApp::perform`/`CVanvas`.

### `src/ui/dialog/mod.rs`
`PROJECT_DIR`:7, `project_directory`:9 (абсолютный путь каталога `projects` — относительный `rfd` молча игнорирует), `pick_project`:20, `pick_project_target`:28 (дописывает расширение), `pick_source`:39, `pick_target`:43, `with_extension`:47. Тесты: 51+.

### `src/canvas/mod.rs`
`Field`:44 (нода, ключ, прямоугольник, режим файлового поля, значение по умолчанию, варианты для `select` и признак числового поля), `CVanvas`:54 (state/graph/registry/engine/textures/history + `text_raster`:61 — кеш растров текста), `new`:71 (builtins + демо-граф Source → Add → Output), `ui`:102 (кадр: `scan`, шаг прохода `step_run` или `refresh_ui` в покое, `textures.poll`, `text_raster.begin_frame`, поля, ввод, отрисовка; `overlays` = поля + кнопки `?`, поэтому клик по ним не двигает ноду; в снимок ввода уходит `engine.fields()`; действие из ПКМ-меню (`MenuAction`) выполняется здесь же), `help_rects`:168 (экранные прямоугольники кнопок `?`), `render_help`:177 (**кнопка `?` в правом верхнем углу заголовка**: фон, глиф и подсказка `on_hover_text` из `help_text` — поле `help` скрипта, иначе «привет»), `field_placements`:212 (текстовые, числовые, файловые поля и `select`), `render_fields`:254 (диспетчер: `select` → `select_field`, остальные → `input_field`), `select_field`:272 (**комбобокс на холсте**: фон, выбранный вариант и треугольник рисуются в масштабе канваса; клик открывает `Popup::menu` со списком `options`, выбор уходит в `set_field`), `input_field`:337 (TextEdit поверх тела + кнопка выбора файла; кегль `FontId::proportional(style.pixels)` — ровно `размер * зум`; у числового поля непечатаемый ввод откатывается к прежнему значению), `copy_selection`:478 / `cut_selection`:498 / `paste_clipboard`:532 (**буфер обмена живёт в `state.clipboard` строкой проекта**, ОС не задействована), `paste_point`:566 (точка из `state.paste_at`, иначе курсор, иначе центр вида; каждый следующий `Ctrl+V` сдвигает копии на `PASTE_OFFSET` 24, счётчик сбрасывается на копировании), `numeric_draft`:736 (пропускает недонабранное число: знак, цифры, одна точка, экспонента). Тесты: 778+ (`frame`:778, `the_help_button_sits_in_the_header_corner`, `ports_print_their_type_and_every_node_shows_a_question_mark`, `a_paste_carries_the_links_and_the_typed_text`, `a_second_paste_lands_beside_the_first_one`, `a_number_node_takes_only_numeric_text`, `numbers_grow_a_row_while_the_last_one_is_filled`, `a_select_field_carries_its_options`, `clicking_a_select_opens_the_option_list`, `no_text_inside_a_node_overlaps_another`, бенчмарк `zoom_frame_cost`).

### `src/canvas/state.rs`
`MIN_ZOOM`/`MAX_ZOOM`:5/6 (0.05 и 16), `ZOOM_STEP`:7 (1.2 на кнопку), `GRID_STEP_MM`:8 (шаг сетки взят из `Node::GRID_STEP`), `SCROLL_SENSITIVITY`/`SCROLL_LIMIT`:10/11 (0.001 на пункт колеса, предел `exp(±0.25)` на кадр), `snap`:13 (округление к шагу сетки), `Run`:18 (`order` + `cursor`; `new`:24, `done`:28, `progress`:32, `advance`:36), `DragMode`:44 (`None`/`Pan`/`MoveNodes`/`ResizeNode` (нода, ручка, стартовая точка и стартовые границы)/`Select`/`NewLink`), `is_idle`:69, `selection_box`:73 (мировой прямоугольник рамки), `CanvasState`:87 (`run`, `run_started`, `last_ms`, `snap_position`, `snap_size`, `hovered_handle` — пара `(NodeId, Handle)`, `clipboard` — строка проекта с копией выделения, `paste_at`/`paste_step` — точка и счётчик сдвига следующих вставок), `zoom_on_position`:134 (**якорь — точка экрана**: мировая точка под ней остаётся на месте), `zoom_by_scroll`:151 (симметричный шаг `exp(scroll * 0.001)`), `zoom_in`/`zoom_out`:160/164 (вокруг центра холста), `center_view`:168, `world_tolerance`:173, `is_selected`:177, `is_running`:181, `start_run`:185 (засечка времени), `finish_run`:190 (снимает проход и запоминает `last_ms`), `elapsed_ms`:198 (идущий проход — живое время, покой — последнее), `selected_ids`:205, `select_only`:209, `toggle`:214, `has_selection`:222. Тесты: 226+ (якорь под курсором, симметрия колеса, пределы зума).

### `src/canvas/input.rs`
`handle_interaction`:23 (hover, скролл-зум через `zoom_by_scroll`, ЛКМ, Del/Backspace, история; `overlays` — клики по полям не двигают ноду; снимок берётся вместе с `engine.fields()`; возвращает `Option<MenuAction>` наверх в `CVCanvas::ui`), `MenuAction`:17 (`Copy`/`Cut`/`Paste` — ПКМ-меню не трогает поля движка, поэтому вставку довершает холст), `snapshot`:138 (строка проекта на текущий граф и поля), `source_path`:142, `script_of`:151, `open_source`:155, `open_node_source`:162, `launch`:173 (**абсолютный путь в системный редактор**: `cmd /c start "" <файл>`, запуск только для существующего файла), `node_menu`:184 (ПКМ: копировать/вырезать/вставить, исходник/удалить, добавить, список нод; без выделения работает по ноде под курсором, `Paste` кладёт точку вставки в `state.paste_at`), `begin_drag`:327 (**порт раньше ручки** → порт → ручка размера → нода → связь → рамка выделения), `finish_drag`:399 (связь + выбор всего, что попало в рамку), `apply_drag`:431 (сдвиг всех выделенных, размер ноды по ручке; обе ветки умеют привязку к сетке), `remove_selection`:481, `update_cursor`:491, `resize_cursor`:515 (стрелка по направлению ручки: `ResizeNwSe`/`ResizeNeSw`/`ResizeHorizontal`/`ResizeVertical`).
История: снимок берётся один раз на кадр с вводом, перемещение нод копит «до» в `state.pending` и пишет один шаг на отпускание кнопки.

### `src/canvas/draw.rs`
Цвета и кегли — из `theme`. `render_background`:12, `render_graph`:18 (связи — **вне экрана пропускаются по рамке контрольных точек**, протяжка, видимые ноды, рамка), `render_readout`:88 (строка из `t!("readout")`), `render_messages`:140, `draw_selection_box`:159, `screen_link`:175, `draw_link`:179, `draw_node`:188 (тело → заголовок → время ноды справа на уровне заголовка, сдвинутое влево на кнопку `?` → **заголовок обрезается по времени** → ручки → **порты последними, поверх ручек**; подпись порта — имя, за ним приглушённый тип `(number)`, весь текст обрезается рамкой ноды; текст идёт через `TextStyle::paint` с общим `TextRaster`), `help_rect`:370 (мировой прямоугольник кнопки `?`: правый верх заголовка, отступ `TITLE_INSET`, сторона `HELP_SIZE`), `draw_handle`:379 (квадрат в центре ручки: 6 px на углах, 5 px на гранях, 9 px под курсором; углы видны всегда приглушённо, все восемь — у выделенной ноды, ярче всего под курсором), `draw_grid`:419 (пропуск при шаге < 4 px и при > 4000 линий), `draw_axes`:459.

### `src/canvas/widgets.rs`
`Placement`:9, `layout`:14, `draw`:31 (принимает `TextRaster`), `body_area`:62 (полоса тела — от низа полосы портов до `FOOTER`), `stack`:72, `row`:102, `draw_element`:133 (диспетчер; `text_input`/`number_input`/`file_input`/`select` — подложка, текст рисует egui), `draw_image`:206 (путь → `get`, байты → `get_bytes`; вне области отсечения даже не спрашивает кэш), `placeholder`:247. Текст элемента центрируется по строке (`Align2::LEFT_CENTER`), кегль и прозрачность даёт `transform::text_style`.

### `src/canvas/textures.rs`
`MAX_BYTES`/`MAX_SIDE`:9/10, `Decoded`:12, `Entry`:14, `BytesMemo`:20 (len + отпечаток начала и конца + ключ), `Textures`:27 (кэш + `pending` + `bytes` + канал), `new`:37, `poll`:50 (забрать готовые декоды и загрузить в GPU), `clear`:71 (сброс кэша при закрытии проекта), `loaded`/`settled`/`entry`:80/86/91 (только тесты), `get`:97 (кэш по пути и mtime, иначе задача в `rayon::spawn` и `None`), `get_bytes`:120 (то же для байтов; ключ — отпечаток содержимого), `bytes_memo`:140 (**не хеширует буфер заново**: один и тот же указатель, длина и отпечаток начала/конца дают готовый ключ — 1.2 МБ считались 5–7 мс каждый кадр), `resolve`:173, `bytes_key`:188, `sample`:199, `decode`:212, `decode_bytes`:228 (общий разбор для файла и памяти). Тесты: 276+ (бенчмарк `bytes_memo_cost`: первое содержимое 7 мс, 60 повторов 0.2 мс).

### `src/canvas/palette.rs`
`render`:5 — фильтр по имени/категории, иначе меню по категориям; возвращает выбранный `KindId`.

### `src/canvas/theme.rs`
Цвета:3-34 (сетка и оси:3-5, нода:7-15, связь:17-20, порты:22-24, тип порта `TEXT_TYPE`:25, текст и дорожки:27-34, кнопка `?`:32-34) и 56-65 (`SELECT_BOX_*`, readout, сообщения), кегли:40-45 (`TITLE_SIZE` 13, `DURATION_SIZE`/`LABEL_SIZE`/`UNKNOWN_SIZE` 11, `FIELD_SIZE` 13, `PLACEHOLDER_SIZE` 10) и 61/66, отступы (`TITLE_INSET` 8, `PORT_TYPE_GAP` 3, `HELP_SIZE`/`HELP_GAP`), радиусы и стороны ручек:52-55, отступы readout-строки:62-68, пороги сетки:70/71. Всё в мировых единицах, кроме сторон ручек и порогов — они в пикселях.

### `src/canvas/transform.rs`
`MIN_READABLE_PX`/`FULL_OPACITY_PX`:7/8 (4 и 6 px), `TextRaster`:16 (`previous`/`current` — растровые размеры глифов по тексту и миру, `spent`/`forced` — бюджет кадра; `new`:24, `begin_frame`:33 — меняет кадры местами и обнуляет бюджет, `pick`:39 — решает, какой размер растра брать, `note`:73 — копит потраченное время, `reset`:77), `key_of`:85, `TextStyle`:97 (`font` = растровый кегль, `pixels` = ровно `размер * зум`, `world`, `alpha`; `color`:105, `paint`:109 — кладёт `TextShape` и масштабирует его сетку на `pixels / font.size`, возвращает прямоугольник), `text_style`:144 (`Some` от 4 px, ниже — `None`; кегль без потолка и без ступеней, до 6 px текст проявляется), `raster_pixels`:165 (растровый кегль — 4 шага на октаву, не дальше 9% от зума), `CanvasTransform`:171 (`new`:178, `to_screen`:189, `to_world`:196, `bounds_rect`:203, `length`:209, `text`:213). Тесты: 228+ (рост текста за 400%, ровно `размер * зум`, плавность кадр к кадру, дрейф растра, бюджет и принудительное обновление, бенчмарк `zoom_text_cost`).

### `src/project.rs`
`EXTENSION`:10 (`nodera`), `HEADER`:11 (`nodera|1`), `Fields`:13 (карта «нода → ключ → значение»), `SavedNode`:16 (с `size`), `SavedLink`:24, `SavedField`:32, `Project`:39, `save`:45, `to_string`:56 (снимки для истории; строки `node|id|kind|x|y|w|h` и `field|id|key|value`), `copy`:60 (тот же формат, но только выделенные ноды и связи между ними — строка уходит во внутренний буфер обмена), `paste`:74 (разбор буфера, сдвиг группы к точке вставки, новые id, восстановление связей, размеров и полей), `load`:104, `parse`:109 (разбор строки, ошибки с номером; принимает и старый `node|id|kind|x|y` — размер по умолчанию), `write`:142 (общий писатель для файла и копии; `keep` ограничивает набор нод), `parse_number`:175, `escape`:187/`unescape`:203 (значение не ломает формат: `\|`, `\\`, `\n`, `\r`), `create_parent`:225. Тесты: 232+.

### `src/graph.rs`
`NodeId`:4, `PortKind`:7, `PortRef`:13, `Link`:20, `Handle`:26 — восемь ручек (`TopLeft`/`Top`/`TopRight`/`Right`/`BottomRight`/`Bottom`/`BottomLeft`/`Left`), `ALL`:38 (порядок обхода: сначала углы, потом края), `west`/`east`/`north`/`south`:49/53/57/61 (какие грани тянет ручка), `Port`:67 (**имя порта + необязательный тип**; `new`:72 — без типа, `typed`:80 — с типом; сравнивается и хешируется целиком, поэтому тип входит в `ui_stamp`), `Node`:91 — поля `inputs`/`outputs`:97/98 (`Vec<Port>`), поле `size`:96 (заданный пользователем размер, `(0, 0)` = по содержимому), константы `DEFAULT_WIDTH`/`MIN_WIDTH`/`HEADER_HEIGHT`/`PORT_ROW`/`FOOTER`/`GRID_STEP`:103-108, `default_size`:110, `body`:99, `rows`:114, `content_height`:118 (высота по портам и телу), `width`:122 (`max(MIN_WIDTH, size.0)`), `height`:126 (`max(content_height, size.1)`), `resize`:130 (клампы: ширина ≥ `MIN_WIDTH`, высота ≥ содержимого; через него идут и `add_node`, и загрузка проекта), `bounds`:137, `port_count`:142, `port_label`:146 (имя), `port_type`:150 (`None`, если тип не задан), `port`:156 (общий доступ по индексу), `port_position`:163 (**полоса портов под заголовком**: `max_y - HEADER_HEIGHT - (index + 0.5) * PORT_ROW`, индекс 0 у заголовка; центр сдвинут внутрь на `PORT_RADIUS`, поэтому кружок целиком в ноде), `handle_box`:174 (полоса `reach` вдоль грани либо квадрат в углу), `resize_from` (**протяжка ручки**: стартовые `bounds` + мировой сдвиг; `start.3` — верх, `start.1` — низ, поэтому нижняя грань растёт при движении мыши вниз, а `snap` округляет уже итоговую ширину/высоту до `GRID_STEP`).
`PORT_RADIUS`, `HANDLE_REACH`, `Graph` — `add_node`:259 и `restore_node`:291 (**принимают `&[Port]`**: имена и типы приезжают из реестра), `push_node` (общий конструктор с клампом размера), `bring_to_front`, `remove_node`, `connect`, `link`, `link_endpoints`, `node_at`, `handle_at` (возвращает `(NodeId, Handle)`), `port_at`, `link_at`.
Свободные: `link_points`:392, `bezier_point`:397, приватные `contains`:406, `distance`:410, `distance_to_segment`:414, `distance_to_link`:426. Тесты: 440+.

### `src/nodes.rs`
`KindId`:7, `NodeKind`:9 (+`matches`:19 — порты `Vec<Port>`, поле `help`), `KindSpec`:25 (+`new`:35 — имена без типов), `NodeRegistry`:46 — `empty`:58, `with_builtins`:65 (10 builtin-типов), `register`:80, `register_or_update`:96, `remove_scripted`:108, `sync_instances`:115, `kind`:139, `id_of`:143, `grouped`:150, `matching`:160, `instantiate`:167 (переносит порты типа в инстанс).

### `src/elements.rs`
Константы `GAP`/`PAD`/`DEFAULT_TEXT_SIZE`/`DEFAULT_IMAGE_HEIGHT`/`DEFAULT_SPACER`/`BAR_HEIGHT`:3-8, `INPUT_HEIGHT`:9, `UNKNOWN_HEIGHT`:10, `FILE_BUTTON_WIDTH`:11 (26), `LINE_SPACING`:13, `FileMode`:20 (`Open`/`Save`), `ImageSource`:26 (`Path`/`Bytes`) — источник картинки, `Element`:32 (`Text`/`Bar`/`Separator`/`Spacer`/`Image`/`Row`/`Column`/`TextInput`/`NumberInput`/`FileInput`/`Select`/`Unknown`), `Element::height`:79, `height`:98, `stack_height`:106, `list_from_lua`:111, `from_lua`:125, `from_table`:136 (разбор по `type`; `file_input` читает `mode`, `select` — `options`), `image_source`:199 (поле `bytes` важнее `source`), `bytes_of`:212 (достаёт `Arc<Vec<u8>>` из userdata без копирования), `options`:222 (таблица строк либо строка через запятую), `children`:243, `is_element`:252, `number`/`string`/`text_of`/`lua_text`:256/264/268/277, `parse_color`:288 (`#rgb`/`#rrggbb`), `digit`:310. Тесты: 315+.

### `src/luau.rs` (корень модуля `luau`)
Константы:26-34 (`SCAN_INTERVAL` 250 мс, `EVAL_INTERVAL` 100 мс, `MESSAGE_TTL` 10 с, `MAX_MESSAGES` 4, `MAX_LOGS` 500, `MAX_READ` 8 МБ), `pub use bytes::Bytes`:25, `pub use value::Value`:26, `LuauEngine`:45 — `new`:67 (интеррупт, `api::install`, `sandbox`), `script_count`:114, `messages`:118, `notify`:124, `report`:128, `logs`:132, `clear_logs`:140, `field`:144, `set_field`:148, `fields`:155 (карта для снимка проекта), `restore_fields`:159 (загрузка проекта: карта заменяется целиком, старые ключи исчезают), `lines`:164, `elements`:168, `duration`:172 (**время последнего `evaluate` ноды в мс**), `clear`:176 (**закрытие проекта**: `reset` + `fields` + `durations` + логи + сброс скана), `reset`:184, `scan`:195 (тик 250 мс), `begin_run`:254 (**начало прохода**: забыть пропавшие ноды, очистить `lines`/`elements`, вернуть топопорядок), `evaluate_node`:263 (**одна нода**: входы, `evaluate`, `ui`, `store`, замер времени), `evaluate`:284 (весь проход разом — только тесты), `refresh_ui`:294 (**тик только `ui`, без `evaluate`** — тела нод живут, когда граф не запущен), `callbacks`:314, `store`:332, `gather_inputs`:355, `call_node`:369, `inputs_table`:413, `fields_table`:436, `call_ui`:460, `guarded`:489, `guarded_multi`:501, `forget_missing`:513, `notice`/`fail`/`push`:522-530, `prune_messages`:546, `trim_logs`:551 (обрезка лога), `now_ms`:558. Тесты: 565+.

### `src/luau/value.rs`
`Value`:7 — `Nil`/`Bool`/`Number`/`Text`/`Bytes`, `from_lua`:15 (userdata `Bytes` → `Value::Bytes`), `to_lua`:32 (`create_userdata` — только он подключает метатаблицу с `__len`/`__index`). Единственное, что пересекает границу Lua ↔ Rust.

### `src/luau/bytes.rs`
`Bytes`:6 (обёртка над `Arc<Vec<u8>>` — клонирование значения бесплатно), `new`:9, `len`:13, `UserData for Bytes`:18 (`__len` — длина, `__index` — байт по номеру с 1 или размер по именам `size`/`count`/`len`/`length`, `__tostring` — `<bytes:N>`), `index_of`:30, `size_of`:44, `byte_at`:48 (номер меньше 1 или больше длины → `nil`). Тесты: 58+.

### `src/luau/script.rs`
`Stamp`:11 (`read`:17 — mtime+размер), `Script`:26 (`init`/`evaluate`/`ui`), `LuauEngine::load_script`:34 (исполняет файл, читает `name`/`category`/`inputs`/`outputs`/`help`), `ports`:79 (**разбор портов**: строка — имя без типа, таблица — пара `{ "имя", "тип" }` или поля `name`/`type`; таблица с непарными ключами даёт ошибку загрузки), `field`:73, `MAX_DEPTH`, `script_files` (**рекурсивный обход подкаталогов `nodes/` до глубины 8**, только `*.luau`, сортировка), `absolute` (пути приводятся к абсолютным — по ним потом открывается исходник), `file_stem`.

### `src/luau/api.rs`
`install`:9 — `print` пишет в общий лог, `nodera` = `read_file`:25, `read_bytes`:29 (байты отдаются userdata `Bytes`, ошибка — вторым значением), `write_file`:41, `file_exists`:47, `bytes`:53 (таблица чисел/строка/байты → `Bytes`; ошибка вторым значением), `decode`:80 (`bytes`, текст формата → текст, ошибка); `table_bytes`:110 (числа клампятся в 0…255), `value_text`:119.

### `src/luau/decode.rs`
`CP1251`:1 и `CP866`:11 — таблицы кодовых страниц для 0x80…0xFF; `decode`:24 — нормализует имя формата и выбирает декодер (`auto (bom)` умеет UTF-8/UTF-16 по BOM, иначе пробует UTF-8 и откатывается на Windows-1251); `automatic`:40, `utf16`:68 (LE/BE, суррогаты через `char::decode_utf16`), `codepage`:84, `latin1`:94, `ascii`:99. Тесты: 95+ (кириллица в 1251 и 866, UTF-16 оба порядка, BOM, Latin-1/ASCII, неизвестный формат).

### `src/luau/io.rs`
`resolve_path`:8 (**абсолютный путь берётся как есть**, относительный — от текущего каталога запуска), `read_file`:25 (лимит 8 МБ), `read_bytes`:44 (тот же резолв и лимит, но `fs::read` — байты не портит UTF-8), `write_file`:63 (создаёт родительские каталоги). Тесты: 81+.

### `src/luau/graph.rs`
`outputs_from`:8 (таблица по именам либо значения по порядку), `outputs_from_table`:22, `evaluation_order`:56 (топопорядок, циклы добиваются в конец). Тесты: 106+.

## Кадр

```
eframe::App::logic → центрирование окна, закрытие, горячие клавиши   app.rs:216
eframe::App::ui    → NoderaApp::draw                                 app.rs:195
  панель меню File/View                                              ui/top/mod.rs:7
    ├ File → Open/Close/Save/Save As/Undo/Redo/Exit                  ui/top/file.rs:6
    └ View → консоль и две привязки к сетке                          ui/top/view.rs:6
  панель транспорта Play/Stop + индикатор и время прохода           ui/bottom/mod.rs:7
  CVanvas::ui                                                        canvas/mod.rs:92
    1. engine.scan(...)                                              luau.rs:195 (не чаще 250 мс)
    2. engine.step_run(...) при проходе, иначе engine.refresh_ui(...) canvas/mod.rs:379 / luau.rs:294 (не чаще 100 мс)
    3. textures.poll(ctx)                                            textures.rs:41
    4. field_placements + sync_bodies                                canvas/mod.rs:149/346
    5. draw::render_background                                       draw.rs:12
    6. input::handle_interaction (overlays = поля, история, поля ввода) input.rs:16
    7. draw::render_graph → widgets::draw                            draw.rs:18 / widgets.rs:31
    8. draw::render_readout + messages                               draw.rs:75
    9. render_fields: TextEdit, комбобокс и кнопка файла поверх тела   canvas/mod.rs:190
   10. controls (панель `+ node`, зум)                               canvas/mod.rs:501
  окно консоли (после панелей, иначе egui его не рисует)              ui/windows/console.rs:6

`Play` сбрасывает значения (`engine.reset`), ставит засечку (`state.start_run`) и заводит
проход `Run { order, cursor }`; кадр считает ноды из очереди порциями по 12 мс
(`canvas/mod.rs:382`), поэтому окно живо и `Stop` успевает снять остаток. Когда очередь
пуста, `finish_run` снимает `run` и кладёт в `last_ms` время прохода; кадр снова зовёт только
`refresh_ui` — тела и поля нод живут, значения стоят. `play()` дополнительно делает первый
шаг сразу, не дожидаясь кадра. `File → Close` (`app.rs:112`) чистит граф, историю, значения,
время, поля, логи и текстуры, оставляя только галочки сетки.
```

Владелец состояния — `NoderaApp` (путь проекта, флаг консоли) и `CVanvas`: `CanvasState` (UI и таймер прохода), `Graph` (данные), `NodeRegistry` (типы), `LuauEngine` (значения, элементы, `fields`, время нод, сообщения, логи), `Textures` (кэш картинок), `History` (снимки проекта). `Graph` не знает про Luau; в отрисовку идут сообщения (`engine.messages`), элементы тела (`engine.elements`), время ноды (`engine.duration`) и значения полей (`engine.field`).

## Контракт нод

`nodes/<категория>/<имя>.luau` возвращает таблицу: `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`, `ui`. Подробности — `nodes/README.md`.

- `inputs` в `evaluate` и `ui` — таблица по именам портов, неподключённый вход = `nil`.
- `state` — значение из `init`, живёт до удаления ноды, переживает перезагрузку скрипта.
- `fields` — третий аргумент: введённые пользователем значения полей (строки), переживают `Stop`.
- Возврат `evaluate` — таблица по именам выходов либо значения по порядку (`return a, b`).
- Возврат `ui` — список элементов тела: `text`, `bar`, `separator`, `spacer`, `image`, `row`, `column`, `text_input`, `number_input`, `file_input`, `select`; неизвестный `type` рисуется плейсхолдером.
- `file_input` (`key`, `value`, `mode = "open" | "save"`) рисует ту же строку ввода плюс кнопку `…` справа: она открывает нативный диалог и кладёт путь в `fields[key]`. Кнопка появляется, если поле шире 42 px. Поле показывается всегда, в том числе когда порт подключён (значение связи имеет приоритет в `evaluate`, `fields` — запасной вариант).
- `select` (`key`, `value`, `options = {...}`) — комбобокс: показывает `fields[key]`, иначе `value`, иначе первый вариант; клик открывает список, выбор сразу пишется в `fields[key]` (поток: `canvas/mod.rs:208`).
- Нода без `evaluate` — транзит: вход `i` → выход `i`; `ui` работает и без `evaluate`.
- Ошибка скрипта не ломает ноду: остаётся последняя рабочая версия, текст ошибки — в левом нижнем углу канваса.
- `print(...)` из скрипта попадает в **View → Console**; там же сообщения движка.

### Файловый API (в песочнице, вместо `io`)

- `nodera.read_file(path)` → `text, err`
- `nodera.read_bytes(path)` → `bytes, err`
- `nodera.write_file(path, text)` → `ok, err`
- `nodera.file_exists(path)` → `bool`
- `nodera.bytes(value)` → `bytes, err` — массив байтов из таблицы чисел (0…255), строки или готовых байтов
- `nodera.decode(bytes, format)` → `text, err` — `Auto (BOM)`, `UTF-8`, `UTF-16 LE/BE`, `Windows-1251`, `CP866`, `Latin-1`, `ASCII`
- Путь абсолютный берётся как есть, относительный — от текущего каталога запуска; `..` разрешён. Чтение ограничено 8 МБ (`luau/io.rs:25`).

| Скрипт | Тип | Категория | Входы | Выходы |
| --- | --- | --- | --- | --- |
| `nodes/math/add.luau` | Add | Math | a, b | result |
| `nodes/math/multiply.luau` | Multiply | Math | a, b | result |
| `nodes/math/clamp.luau` | Clamp | Math | value, low, high | result |
| `nodes/math/sine.luau` | Sine | Math | degrees | value |
| `nodes/input/source.luau` | Source | Input | — | value, value2, value2 |
| `nodes/utility/counter.luau` | Counter | Utility | step | count |
| `nodes/output/output.luau` | Output | Output | value | — |
| `nodes/output/preview.luau` | Preview | Output | value | — |
| `nodes/output/print.luau` | Print | Output | value | — |
| `nodes/input/text_input.luau` | Text Input | Input | — | text |
| `nodes/input/numbers.luau` | Numbers | Input | — | text, count, bytes, ok |
| `nodes/input/number.luau` | Number | Input | — | value, text, ok |
| `nodes/file/file_read.luau` | Read File | File | path | text, ok |
| `nodes/file/file_write.luau` | Write File | File | path, text | ok |
| `nodes/bytes/read_bytes.luau` | Read Bytes | Bytes | — | bytes, ok |
| `nodes/bytes/byte_range.luau` | Byte Range | Bytes | bytes | slice, count, ok |
| `nodes/bytes/bytes_to_text.luau` | Bytes to Text | Bytes | bytes | text, ok |
| `nodes/bytes/from_text.luau` | Text to Bytes | Bytes | text | bytes, count, ok |
| `nodes/bytes/join.luau` | Join Bytes | Bytes | a, b | bytes, count, ok |
| `nodes/bytes/xor.luau` | XOR Bytes | Bytes | bytes, key | bytes, count, ok |
| `nodes/bytes/find.luau` | Find Bytes | Bytes | bytes, pattern | index, ok |
| `nodes/bytes/checksum.luau` | Checksum | Bytes | bytes | sum, count, ok |
| `nodes/text/join.luau` | Text Join | Text | a, b | text, ok |
| `nodes/text/slice.luau` | Text Slice | Text | text | text, count, ok |
| `nodes/text/case.luau` | Text Case | Text | text | text, ok |
| `nodes/text/replace.luau` | Text Replace | Text | text | text, ok |
| `nodes/text/find.luau` | Text Find | Text | text | index, ok |
| `nodes/text/length.luau` | Text Length | Text | text | chars, bytes, ok |
| `nodes/text/number.luau` | Text to Number | Text | text | number, ok |
| `nodes/output/view_image.luau` | View Image | Output | bytes | — |

Builtin-типы без скрипта (`nodes.rs:65`): `Source`, `Number`, `String`, `Add`, `Subtract`, `Multiply`, `Divide`, `Clamp`, `Output`, `Print`. Скрипты с тем же `name` перетирают builtin через `register_or_update`; после скана `nodes/` без скрипта остаются только `String`, `Subtract` и `Divide`.

`Number` (`nodes/input/number.luau`) — одно число в поле `value` типа `number_input`: `evaluate` отдаёт `value` (число), `text` (как набрано) и `ok` (разобралось ли `tonumber`); пустая строка читается как `0`.

`ui` объявлен во всех скриптах, кроме `input/source.luau`, `math/add.luau`, `math/multiply.luau`, `math/clamp.luau`, `math/sine.luau`, `utility/counter.luau` и `output/print.luau`.

`Numbers` держит до 64 строк `value1…value64`: `ui` показывает заполненные строки и одну пустую под последней, `evaluate` берёт все непустые числа, `text` — через запятую, `count` — сколько их, `bytes` — каждый в байт 0…255, `ok` — нет ли нечисловых строк.

## Горячие клавиши

| Клавиши | Действие | Где |
| --- | --- | --- |
| `Ctrl+O` | Открыть проект (нативный диалог) | `app.rs:19`/`107` |
| `Ctrl+W` | Закрыть проект и очистить память | `app.rs:20`/`113` |
| `Ctrl+S` | Сохранить (в текущий файл или диалог) | `app.rs:17`/`122` |
| `Ctrl+Shift+S` | Сохранить как | `app.rs:18`/`139` |
| `Ctrl+Z` | Отменить | `app.rs:21`/`336` |
| `Ctrl+Y`, `Ctrl+Shift+Z` | Вернуть | `app.rs:23`/`347` |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Копировать / вырезать / вставить выделение | `app.rs:30-34`/`215-223` |
| `Ctrl+A` | Выделить всё | `app.rs:36`/`226` |
| `Delete`, `Backspace` | Удалить выделенное | `input.rs:79` |
| колесо | Зум к курсору | `input.rs:39` |
| СКМ + перетаскивание | Пан | `input.rs:66` |
| ПКМ | Меню ноды / палитра | `input.rs:176` |
| двойной ЛКМ | Открыть исходник ноды | `input.rs:34` |

## Инварианты

- `Play` — один проход: `engine.reset()` обнуляет значения и состояние `init`, затем `start_run` ставит засечку и заводится `Run { order, cursor }` (топопорядок), и кадр считает очередь порциями по 12 мс (`canvas/mod.rs:264`/`290`, `luau.rs:254`). Проход кончился — `finish_run` снимает `run` и запоминает время, дальше только `refresh_ui`. `Stop` просто снимает `run`: остаток очереди не считается, значения остаются (`canvas/mod.rs:273`). Вечного счёта в кадре нет, `Pause` убран.
- `Run` живёт в `state.rs:18`; кнопки транспорта — моментальные (подсветка только под курсором), ход прохода показывает `ui/bottom/status.rs:10` (`running N/M`, в покое `idle`) и рядом время в мс (`state.rs:198`).
- Время считается на двух уровнях: полное — `run_started`/`last_ms` в `CanvasState` (`state.rs:185`/`190`), по ноде — `durations` в движке, замер в `evaluate_node` (`luau.rs:263`). Нода рисует своё время в правом верхнем углу заголовка (`draw.rs:180`), `Play` обнуляет оба (`luau.rs:174`), `Stop` оставляет.
- Размер ноды задаёт пользователь: `size` (`graph.rs:71`) — пол, а не потолок, поэтому `width()` ≥ `MIN_WIDTH`, `height()` ≥ `content_height()` (порты + тело + заголовок), `resize` клампит оба (`graph.rs:105`). Тело растёт по элементам, нода — по протяжке за ручку.
- Ручки размера — восемь штук: четыре угла и четыре середины граней (`graph.rs:26`), `handle_box` даёт полосу `HANDLE_REACH` (12 px) вдоль грани или квадрат в углу (`graph.rs:143`). Ловятся раньше порта и ноды (`input.rs:281`), курсор — по направлению ручки (`input.rs:469`). Знак сдвига берётся из мировых координат (ось Y вверх), поэтому тяга вниз увеличивает высоту, а вверх — уменьшает (`graph.rs:162`). Углы нарисованы всегда (`draw.rs:307`), поэтому ручку видно и без выделения; протяжка — один шаг истории, как перемещение (`input.rs:385`, `state.pending`).
- Привязка к сетке — два независимых флага: `snap_position` (перемещение) и `snap_size` (размер), галочки в меню `View` (`ui/top/view.rs:6`), округление к `GRID_STEP_MM` = 10 (`state.rs:13`).
- Порты лежат в полосе **под заголовком**: `[max_y - HEADER_HEIGHT - rows*PORT_ROW, max_y - HEADER_HEIGHT]`, индекс 0 — верхний ряд (`graph.rs:163`), центр сдвинут внутрь ноды на `PORT_RADIUS`, поэтому кружок не пересекает рамку; тело ноды начинается под полосой портов (`canvas/widgets.rs:60`). Порты не пересекаются с заголовком, а рисуются последними — поверх ручек размера (`draw.rs:285`), и в hover порт проверяется раньше ручки (`input.rs:43`/`281`), поэтому кружок всегда ловит мышь. Подпись порта — имя, за ним приглушённый тип в скобках (`a (number)`), у входов вправо от имени, у выходов влево; вся подпись обрезается рамкой ноды (`draw.rs:285`). Время ноды — справа на линии заголовка, сдвинутое влево на кнопку `?`, которая стоит в правом верхнем углу заголовка (`draw.rs:240`/`370`). Закреплено тестами `graph.rs:621`/`653`, `canvas/mod.rs:761` и `ports_print_their_type_and_every_node_shows_a_question_mark`.
- Кнопка (`ui/widgets.rs:19`) сама рисует фон: обычный, `BUTTON_BG_HOVER` при наведении и `BUTTON_BG_PRESSED`, пока кнопка удерживается. Постоянно «нажатой» кнопки нет ни у транспорта, ни в меню; подсветка пунктов меню — только при наведении (`ui/widgets.rs:62`).
- Выделение — список `NodeId` (`state.rs:98`). ЛКМ по пустому месту тянет рамку и добавляет всё, что в неё попало (`input.rs:377`); Shift добавляет к списку (`input.rs:314`).
- Если нода уже выделена, перетаскивание двигает **все** выделенные: `begin_drag` запоминает стартовые позиции, `apply_drag` двигает их одним сдвигом (`input.rs:281`/`385`).
- История — снимки текста проекта. Снимок берётся один раз за кадр, где вообще есть ввод; перемещение нод копит состояние «до» в `state.pending` и пишет один шаг на отпускание кнопки, поэтому перетаскивание отменяется одним `Ctrl+Z`. Лимит 128 шагов (`history.rs:1`).
- Загрузка проекта пишет шаг истории, поэтому открытие файла тоже отменяется.
- `evaluate` исполняется в UI-потоке, бюджет 50 мс на вызов (`luau.rs:29`, `guarded`:479).
- Результаты (`engine.lines`) в ноде не рисуются, хранятся для будущего вывода.
- Высота тела ноды = `elements::height` её элементов, пересчитывается каждый кадр в `sync_bodies` (`canvas/mod.rs:265`), поэтому `bounds`, `port_position` и hit-testing учитывают элементы автоматически.
- `ui` вызывается в тике (`luau.rs:460`): при игре — после `evaluate` (`luau.rs:263`), в покое — отдельным `refresh_ui` (`luau.rs:294`). Поэтому поле ввода у только что поставленной ноды видно сразу, до первого `Play`. Во время отрисовки Lua не исполняется.
- Поля ввода рисуются egui поверх тела (`canvas/mod.rs:187`), их прямоугольники те же, что и у элементов (`widgets.rs:14`); клик по полю не двигает ноду (`input.rs:16`, `overlays`). Кегль поля — `FontId::proportional(style.pixels)` из `transform::text_style` (`canvas/mod.rs:196`), то есть ровно `размер * зум`, а не стиль всего приложения; текст в поле центрируется по строке (`canvas/mod.rs:217`).
- Элементы живут и в покое: `refresh_ui` (`luau.rs:294`) перерисовывает тела каждый кадр, значения при этом стоят. `Stop` значения не трогает, `fields` сохраняются и при `Play`, и при `Stop`.
- Текст нод тянется за зумом без потолка и без ступеней: `text_style` даёт `pixels = размер * зум` (`transform.rs:144`), а `TextStyle::paint` берёт раскладку на ближайшем растровом кегле (4 шага на октаву, `raster_pixels`:165 — не дальше 9% от нужного) и масштабирует сетку текста на остаток (`transform.rs:109`). Поэтому размер меняется непрерывно, а глифы пересчитываются не каждый кадр, а только при смене растра — это и держит зум быстрым. `TextRaster` (`transform.rs:16`) помнит растровый кегль каждого текста и тратит на растрирование не больше 3 мс за кадр (`RASTER_BUDGET`), не больше 3 принудительных обновлений за кадр при отставании больше двух раз (`RASTER_FORCE_DRIFT`); остальное доезжает за следующие кадры. Ниже 4 px текст не рисуется, от 4 до 6 px проявляется (`transform.rs:7`/`8`). Кегль, отступы и центрирование берут один и тот же зум, текст всегда по центру своей строки (`widgets.rs:133`), время в заголовке справа, а заголовок обрезается по нему (`draw.rs:188`). Пиксельная привязка текста включена (штатная `round_text_to_pixels`), поэтому и панели, и холст не мылятся; шрифт интерфейса — системный `Segoe UI` (`ui/fonts.rs:10`), иначе `Ubuntu-Light`.
- Зум держит точку под якорем: `zoom_on_position` (`state.rs:134`) пересчитывает пан так, что мировая точка под курсором остаётся на месте, поэтому колесо приближает то, на что смотрит курсор, а не сдвигает холст. Шаг колеса симметричный — `exp(scroll * 0.001)`, но не больше `exp(0.25)` за кадр (`state.rs:151`); кнопки `+`/`−` дают 1.2 вокруг центра (`state.rs:160`/`164`); пределы 0.05…16 (`state.rs:5`/`6`). Закреплено тестами `state.rs:250`, `canvas/mod.rs:1638`/`1666`.
- Сетка пропускается, если шаг меньше 4 px или линий больше 4000 (`draw.rs:359`); ноды вне экрана не рисуются (`draw.rs:66`), связи — тоже, по рамке своих контрольных точек (`draw.rs:34`), а картинка вне области отсечения даже не спрашивает кэш текстур (`widgets.rs:210`). Кадр с 43 нодами при непрерывном зуме стоит ≈9 мс в среднем и ≈32 мс худший на 40 кадрах (debug, бенчмарк `canvas::tests::zoom_frame_cost`); худший кадр — холодный атлас глифов.
- Картинки декодятся в пуле `rayon`, а не в UI-потоке: `get` (путь) и `get_bytes` (память) ставят задачу и возвращают `None` (рисуется плейсхолдер), `poll` забирает результат и грузит текстуру. Кэш — по пути и mtime либо по отпечатку содержимого; лимиты 16 МБ и 4096 px, провал запоминается до изменения источника (`textures.rs:87`/`110`).
- Текст интерфейса берётся из `locales/en.yml` через `t!`; отсутствующий ключ макрос вернёт сам ключ, а `log-miss-tr` напишет предупреждение через `log`.
- Скан скриптов — 250 мс, TTL сообщения — 10 с, максимум 4 сообщения, лог консоли — до 500 строк.
- Песочница Luau включена (`luau.rs:105`); доступны `print`, `math`, `string`, `table`, `typeof` и безопасный набор, плюс таблица `nodera` (файлы).
- Поля ввода едут и в проекте, и в истории: строки `field|id|key|value` (`project.rs:56`/`109`, экранирование `escape`/`unescape`), снимок берёт `engine.fields()` (`canvas/mod.rs:400`), возврат — `install` (`canvas/mod.rs:451` + `restored_fields:543`). Загрузка заменяет карту полей целиком, поэтому значения прежнего проекта не липнут к новым нодам. Набор в поле по-прежнему не пишет шаг истории на каждую букву.
- Массив байтов: `nodera.read_bytes` → `Value::Bytes` (`luau/io.rs:44`, `luau.rs:155`), по связям едет `Arc`, в Lua это userdata `Bytes` с `#data`, `data[i]` и `data.size` (`luau/bytes.rs:18`). Создавать её можно только через `create_userdata` — `create_any_userdata` оставляет пустую метатаблицу без метаметодов.
- `nodera.bytes(values)` (`luau/api.rs:53`) собирает `Bytes` из таблицы чисел 0…255, строки или готовых байтов; без него вернуть байты из `evaluate` нельзя — таблица ушла бы по проводу как текст `<table>`.
- `nodera.decode(bytes, format)` (`luau/api.rs:80`, `luau/decode.rs:24`) переводит байты в текст по имени формата: `Auto (BOM)`, `UTF-8`, `UTF-16 LE/BE`, `Windows-1251`, `CP866`, `Latin-1`, `ASCII`; неизвестный формат возвращает ошибку вторым значением, а не роняет ноду.
- `select` (`elements.rs:69`, `canvas/mod.rs:208`) — комбобокс в теле ноды: значение хранится в `fields[key]`, подсказка `value` действует, пока пользователь ничего не выбрал; список вариантов рисуется в отдельном egui-попапе, поэтому всплывает поверх любых нод.
- Картинка из памяти: `{ type = "image", bytes = ... }` → `ImageSource::Bytes` (`elements.rs:26`/`188`) → `Textures::get_bytes` (`textures.rs:120`), кэш по отпечатку содержимого; путь остаётся вариантом по умолчанию. Пока декод идёт, рисуется плейсхолдер `no image`. Отпечаток считается один раз на буфер (`bytes_memo`:140): повторный кадр берёт ключ по указателю, длине и отпечатку начала/конца, поэтому мегабайтная картинка не хешируется каждый кадр.
- Проект — текстовый файл `*.nodera` с заголовком `nodera|1`; строка ноды `node|id|kind|x|y|w|h` (старая, без `w`/`h`, читается с размером по умолчанию); тип берётся по имени, неизвестный тип пропускается с сообщением (`canvas/mod.rs:451`).
- `File → Close` (`app.rs:112`) возвращает редактор в стартовое состояние: пустой граф, пустая история, сброшенные значения, время, поля, логи и текстуры (`canvas/mod.rs:365`, `luau.rs:176`, `textures.rs:62`); `project` обнуляется. Галочки сетки переживают закрытие.
- Горячая перезагрузка: тип обновляется по `name`, инстансы сохраняют id, порты синхронизируются, связи с исчезнувшими портами удаляются (`nodes.rs:115`).
- Связь допустима только выход → вход, не сам с собой; на входе остаётся последняя связь (`graph.rs:305`).
- Нативные диалоги (`rfd`) исполняются в UI-потоке и переживают COM: winit инициализирует апартамент до старта eframe, а `rfd` вызывает `CoInitializeEx` повторно и получает `S_FALSE`.

## Индекс задач

- Добавить тип ноды на Rust → `nodes.rs:65`; на Luau → новый файл в `nodes/<категория>/` + `nodes/README.md`.
- Новый тип элемента тела (`ui` из Luau) → `elements.rs:32`/`136` (разбор) + `canvas/mod.rs:149`/`190` (раскладка и ввод) + `canvas/widgets.rs:133` (подложка) + `nodes/README.md`.
- Комбобокс в теле ноды → `canvas/mod.rs:208`; варианты приходят из Lua полем `options`.
- Шрифт интерфейса → `ui/fonts.rs:10`; размеры панелей → `ui/widgets.rs:3-15`.
- Новая функция песочницы Luau (`nodera.*`) → `luau/api.rs:23` + `nodes/README.md`.
- Новая строка интерфейса → ключ в `locales/en.yml` + `t!("...")` на месте.
- Порты, размеры и hit-testing ноды → `graph.rs:66`/`143`/`352`/`361`/`382`.
- Связи и их геометрия → `graph.rs:305`/`338`/`392`.
- ПКМ-меню и палитра → `input.rs:176`, `palette.rs:5`.
- Открыть исходник ноды (ПКМ или двойной клик) → `input.rs:147`/`154`/`165`, пути → `luau/script.rs:93`.
- Отрисовка ноды → `draw.rs:188`, ручки размера → `draw.rs:319`, время ноды → `draw.rs:188`, цвета и кегли → `theme.rs`.
- Пересчёт, порядок, ошибки Luau → `luau.rs:254`/`253`/`refresh_ui:284`/`luau/graph.rs:56`/`luau/script.rs:33`.
- Время выполнения: замер → `luau.rs:263`, хранение → `luau.rs:172`, общий таймер → `state.rs:185`/`198`, показ → `ui/bottom/status.rs:10` и `draw.rs:180`.
- Закрытие проекта → `app.rs:113`, очистка → `canvas/mod.rs:277` + `luau.rs:176` + `textures.rs:62`.
- Поля ввода: схема → `elements.rs:32`, раскладка → `widgets.rs:14`, отрисовка → `canvas/mod.rs:183`, значения → `luau.rs:144`/`436`.
- Поле с кнопкой выбора файла → `elements.rs:20` (`FileMode`), `nodes/file/file_read.luau`, отрисовка `canvas/mod.rs:183`.
- Консоль: логи → `luau.rs:132`/`luau/api.rs:9`, окно → `ui/windows/console.rs:6`.
- Сохранение/открытие проекта: формат → `project.rs:45`/`104` (включая строки полей), нативный диалог → `ui/dialog/mod.rs:20`/`28`, применение → `canvas/mod.rs:324`/`362`.
- Массив байтов и картинка из памяти → `luau/bytes.rs`, `luau/io.rs:44`, `elements.rs:26`/`188`, `textures.rs:120`/`140`, ноды `nodes/bytes/read_bytes.luau` и `nodes/output/view_image.luau`.
- Отмена и возврат → `history.rs:14`, снимки → `canvas/mod.rs:319`/`323`, клавиши → `app.rs:159`.
- Горячие клавиши → `app.rs:11-36`/`193`, подсказки в меню → `ui/widgets.rs:62`.
- Буфер обмена нодами (`Ctrl+C`/`X`/`V`) → `app.rs:193` (чтение клавиш), `canvas/mod.rs:478`/`498`/`532` (копия, вырезка, вставка), хранение → `state.rs:107`; ОС не задействована.
- Строки ввода и системный буфер → `app.rs:51` (`forward_to_text_edit`) и `app.rs:73` (`system_text`), опция окна → `main.rs:22` (`clipboard_shortcuts: false`).
- Типы портов: разбор из скрипта → `luau/script.rs:79`, данные → `graph.rs:67`, подпись на ноде → `draw.rs:296`, пример → `nodes/README.md`.
- Кнопка `?` со справкой → геометрия `draw.rs:370`, рисование и подсказка → `canvas/mod.rs:168`/`177`, текст → поле `help` в скрипте (`luau/script.rs:34`).
- Выделение рамкой и массовое перемещение → `input.rs:281`/`353`/`385`, отрисовка рамки → `draw.rs:159`.
- Размер ноды: данные и клампы → `graph.rs:105`, ручки → `graph.rs:26`/`143`/`352`, протяжка → `graph.rs:162`/`input.rs:385`, отрисовка → `draw.rs:319`, курсор → `input.rs:469`.
- Привязка к сетке: галочки → `ui/top/view.rs:6`, флаги → `state.rs:87`, округление → `state.rs:13`, применение → `input.rs:385` и `graph.rs:162`.
- Текст, тянущийся за зумом: кегль ровно `размер * зум` и растр → `transform.rs:144`/`165`, кеш растра и бюджет → `transform.rs:16`, отрисовка сеткой → `transform.rs:109`, кегли и цвета → `theme.rs`, применение → `draw.rs:188`, `widgets.rs:133`, `canvas/mod.rs:196`; якорь зума → `state.rs:134`.
- Производительность картинок → `textures.rs:50`/`97`/`120`/`140`/`228`; отсечение картинки по клипу → `widgets.rs:210`.
- Производительность зума: растр текста → `transform.rs:16`/`109`, отсечение нод → `draw.rs:66`, связей → `draw.rs:34`, замеры → бенчмарки `zoom_text_cost`/`zoom_frame_cost`.
- Верхняя панель `File`/`View` → `ui/top/*`, нижняя → `ui/bottom/*` (+ `status.rs` — индикатор прохода и время).
- Стиль кнопок → `ui/widgets.rs:19`/`108` (40×25, радиус 3, шрифт 12, hover и press).
- Высота ноды и позиции портов → `graph.rs:93`/`132`, тело ноды → `graph.rs:74`, `canvas/mod.rs:265`.
- Кастомные элементы ноды: схема и высота → `elements.rs:32`/`92`, раскладка → `widgets.rs:14`, пример → `nodes/output/preview.luau`.
- Картинки: кэш, байты и резолв пути → `textures.rs:87`/`110`/`130`, лимиты и декод → `textures.rs:172`.
- Хук `ui` в движке → `luau.rs:460`/`luau/script.rs:33`, вызов в тике → `luau.rs:263`/`284`.
- Новый модуль движка → файл в `src/luau/` + `mod` в `src/luau.rs:1-5`.
