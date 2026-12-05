# Карта проекта Nodera

Ручной документ для быстрого входа ИИ и человека. Обновляй при добавлении/переименовании файлов, портов нод и публичного API.

Срез: 2026-12-05, `cargo test` — 107 тестов проходят.

## Что это

Редактор нодовых графов на Rust (egui/eframe). Логика нод пишется на Luau (`mlua`, `luau` + `vendored`, песочница включена). Скрипты лежат в `nodes/*.luau` и подхватываются на лету. Проекты сохраняются в `*.nodera`. Весь интерфейс — только английский, строки берутся из `locales/en.yml` через `rust-i18n`.

## Как читать проект (экономия токенов)

- Токены файла = байты / 4, см. колонку ниже: решай по ней, читать целиком или диапазоном.
- Файл → строку: `read_range mode=lines start=N end=M`.
- Структура без чтения тела: `read_range mode=outline`.
- Поиск символа: `read_range mode=symbol`.
- Тесты живут в `mod tests` в конце модуля — для правок логики их читать не нужно.

## Стек и сборка

- Rust 2024, toolchain `stable-x86_64-pc-windows-msvc` (`rust-toolchain.toml`).
- Зависимости: `eframe`/`egui` 0.38, `mlua` 0.12.3 (`luau`, `vendored`), `image` 0.25 (png, jpeg), `rayon` 1.12, `rfd` 0.17, `rust-i18n` 4.0 (`log-miss-tr`), `log` 0.4. Сеть не нужна: всё уже в локальном кэше cargo, сборка идёт с `--offline`.
- `log` нужен только потому, что `log-miss-tr` логирует отсутствующий ключ через крейт `log`; подписчика нет, сообщение уходит в никуда.
- Каталог сборки: `.build` (в `.gitignore`), релиз — `lto`, `strip`, `codegen-units = 1`.
- `cargo test --offline` — 107 тестов (22 `graph`, 12 `elements`, 20 `luau` (10 движок, 5 `io`, 2 `bytes`, 3 `luau::graph`), 23 `canvas`, 4 `canvas::transform`, 5 `textures`, 4 `history`, 6 `project`, 2 `dialog`, 9 `main`).
- `cargo run` — окно 1280x800; скрипты читаются из `nodes` относительно текущего каталога запуска.

## Файлы

Верхний уровень — точка входа и приложение, `src/ui/` — весь интерфейс, `src/canvas/` — холст, `src/luau/` — движок Luau по частям.

| Файл | Строк | ~Токенов | Назначение |
| --- | --- | --- | --- |
| `src/main.rs` | 323 | 2.6k | Точка входа: объявление модулей, `rust_i18n::i18n!("locales")`, `eframe::run_native`, тесты кадра приложения. |
| `src/i18n.rs` | 5 | <0.1k | Язык: `LOCALE = "en"`, `install()` → `set_locale`. |
| `src/app.rs` | 239 | 1.6k | `NoderaApp`: состояние окна, `Action`, открытие/закрытие/сохранение проекта, горячие клавиши, каркас кадра. |
| `src/history.rs` | 102 | 0.6k | Отмена/возврат: стек снимков проекта (строки), лимит 128 шагов. |
| `src/ui/mod.rs` | 5 | <0.1k | Список подмодулей интерфейса. |
| `src/ui/widgets.rs` | 152 | 1.2k | Кнопки: `button` (hover/press), индикатор режима `status`, пункт меню `action`, триггер `menu_button`. |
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
| `src/canvas/mod.rs` | 1278 | 9.5k | `CVanvas`: сборка холста, поля ввода, проход/стоп/закрытие проекта, снимки с полями и отмена, тесты кадра. |
| `src/canvas/state.rs` | 202 | 1.2k | Состояние UI: проход и его таймер, зум, пан, `DragMode`, выделение (список), меню, фильтр. |
| `src/canvas/input.rs` | 478 | 3.5k | Интеракция: hover (порт важнее ручки), рамка выделения, массовое перемещение, восемь ручек размера, связи, удаление, ПКМ-меню, запуск исходника, снимки для истории. |
| `src/canvas/draw.rs` | 411 | 3.0k | Отрисовка: сетка, оси, связи, ноды с ручками, портами поверх ручек и временем, рамка выделения, текст с LOD, сообщения, readout. |
| `src/canvas/widgets.rs` | 256 | 1.9k | Раскладка и отрисовка тела ноды: `layout` даёт прямоугольники элементов, рисование и поля ввода берут одну раскладку; картинка из пути или из байтов. |
| `src/canvas/textures.rs` | 322 | 2.3k | Кэш текстур: резолв, фоновый декод PNG/JPEG в `rayon` (по пути и по байтам), лимиты, переиспользование по mtime, полная очистка при закрытии проекта. |
| `src/canvas/palette.rs` | 47 | 0.3k | UI палитры: фильтр и категории; используется ПКМ-меню и кнопкой `+ node`. |
| `src/canvas/transform.rs` | 83 | 0.5k | Мировые ↔ экранные координаты (ось Y вверх) и LOD шрифта: `font_px` (шаг 0.5 px). |
| `src/graph.rs` | 820 | 6.3k | Чистые данные графа: ноды, порты, связи, восемь ручек размера, hit-testing, геометрия безье. Luau и UI не знает. |
| `src/nodes.rs` | 186 | 1.4k | Реестр типов нод: `KindId`, спеки, upsert/удаление, синхронизация инстансов с типами. |
| `src/elements.rs` | 465 | 3.2k | Схема элементов ноды: разбор из Luau, источник картинки (путь или байты), цвета, высота в мировых единицах. Про egui не знает. |
| `src/luau.rs` | 935 | 7.0k | Ядро движка Luau: `LuauEngine`, скан `nodes/`, hot reload, топопорядок, песочница, бюджет, `fields` (с доступом и восстановлением), время ноды, логи, `ui`-элементы, `clear`. |
| `src/luau/value.rs` | 43 | 0.3k | `Value` — значение на проводе (`Nil`/`Bool`/`Number`/`Text`/`Bytes`) и переходы в Lua и обратно. |
| `src/luau/bytes.rs` | 96 | 0.7k | `Bytes` — массив байтов как userdata Luau: метаметоды `__len`, `__index` (номер → байт, `size`/`count`/`len` → длина), `__tostring`. |
| `src/luau/script.rs` | 108 | 0.7k | Загрузка скрипта: `Stamp` (mtime+размер), `Script` (`init`/`evaluate`/`ui`), `load_script`, обход каталога `nodes/` с абсолютными путями. |
| `src/luau/api.rs` | 65 | 0.5k | Lua-глобали: `print` → логи и таблица `nodera` (`read_file`, `read_bytes`, `write_file`, `file_exists`). |
| `src/luau/io.rs` | 140 | 1.0k | **IO — чтение/запись файла**: `resolve_path` (абсолютный как есть, относительный от текущего каталога), `read_file`, `read_bytes`, `write_file`, лимит 8 МБ. |
| `src/luau/graph.rs` | 148 | 1.0k | Мост к графу: топологический порядок `evaluation_order`, разбор возврата `evaluate` (`outputs_from`). |
| `locales/en.yml` | 69 | 0.5k | Английский каталог строк, вложенные ключи. |
| `nodes/README.md` | 152 | 3.2k | Контракт нод на Luau: поля, `fields`, типы элементов, файловый API, массив байтов, консоль. |
| `nodes/*.luau` | 10-43 | <0.1k | 15 скриптов-нод. |
| `nodes/assets/logo.png` | — | — | Демо-картинка 128×128 для `preview.luau`. |

Итого `src` ≈ 7.6k строк, ≈ 55k токенов.

## API по модулям (имя:строка)

### `src/main.rs`
Объявления модулей:1-10, `rust_i18n::i18n!("locales", fallback = "en")`:12 (строго в корне крейта — макрос `t!` ищет `_rust_i18n_t` только там), `main`:16 (`i18n::install`, `run_native`). Тесты: 30+ (`app`:33, `texts`:45, `run`:56 — два прохода кадра, иначе окна ещё не нарисованы).

### `src/app.rs`
`WINDOW_BG`:9, горячие клавиши `SAVE`/`SAVE_AS`/`OPEN`/`CLOSE`/`UNDO`/`REDO`/`REDO_ALT`:11-28, `Action`:30 (Open/Close/Save/SaveAs/Undo/Redo/ToggleConsole/ToggleSnapPosition/ToggleSnapSize/Exit), `NoderaApp`:43 (canvas, project, console, centered, closing), `new`:52 (в нём же `round_text_to_pixels = false` (`app.rs:53`) — текст на холсте не прыгает по пикселям), `headless`:66 (только тесты), `can_undo`/`can_redo`:76/80, `perform`:84 (диспетчер `Action`), `open`:107 (нативный диалог → `load`), `close`:113 (закрыть проект: `canvas.close` + `project = None`), `save`:122 (путь проекта или диалог), `save_as`:139, `load`:147, `shortcuts`:159 (`consume_shortcut`, сначала Shift-варианты), `draw`:195 (панели + окно консоли после них), `logic`:216 (центрирование окна, закрытие, шорткаты), `ui`:232, `clear_color`:236.

### `src/history.rs`
`LIMIT`:1 (128), `History`:4, `new`:10, `record`:14 (пустой шаг не пишется), `undo`:30, `redo`:36, `can_undo`/`can_redo`:42/46. Снимок — строка формата проекта, поэтому история не знает про граф.

### `src/i18n.rs`
`LOCALE`:1, `install`:3.

### `src/ui/widgets.rs`
Константы:3-15 (кнопка 40×25, радиус 3, шрифт 12, пункт меню 240×22, точка 8 px), `button`:19 (своя отрисовка: обычный фон / `BUTTON_BG_HOVER` при наведении / `BUTTON_BG_PRESSED`, пока кнопка удерживается), `status`:53 (точка индикатора + подпись), `action`:62 (пункт меню: подпись слева, подсказка клавиш справа, подсветка только при наведении), `galley`:101, `menu_button`:108 (статичный триггер через `MenuButton::from_button`).

### `src/ui/top/*`, `src/ui/bottom/*`, `src/ui/windows/*`
`top::bar`:7, `top::file::menu`:7 (Open/Close/Save/Save As/Undo/Redo/Exit), `top::view::menu`:6 (консоль + две привязки к сетке), `bottom::bar`:7 (Play/Stop + `status::indicator`), `bottom::play::button`:6, `bottom::stop::button`:6, `bottom::status::indicator`:10 (точка и подпись по `CanvasState::run` плюс `CanvasState::elapsed_ms`), `console::show`:6. Каждая кнопка и каждый пункт меню — отдельный файл; все они ходят в `NoderaApp::perform`/`CVanvas`.

### `src/ui/dialog/mod.rs`
`PROJECT_DIR`:7, `project_directory`:9 (абсолютный путь каталога `projects` — относительный `rfd` молча игнорирует), `pick_project`:20, `pick_project_target`:28 (дописывает расширение), `pick_source`:39, `pick_target`:43, `with_extension`:47. Тесты: 51+.

### `src/canvas/mod.rs`
`Field`:35 (нода, ключ, прямоугольник, режим файлового поля), `CVanvas`:42 (state/graph/registry/engine/textures/history), `new`:58 (builtins + демо-граф Source → Add → Output), `ui`:88 (кадр: `scan`, шаг прохода `step_run` или `refresh_ui` в покое, `textures.poll`, поля, ввод, отрисовка; в снимок ввода уходит `engine.fields()`), `field_placements`:141, `render_fields`:182 (TextEdit поверх тела + кнопка выбора файла, шрифт через `transform::font_px`; правка идёт в `set_field`), `sync_bodies`:261, `play`:267 (**`reset` + `start_run` + начало прохода**), `stop`:276 (снимает проход, значения остаются), `close`:280 (пустой граф, `History::new`, `engine.clear`, `textures.clear`, состояние сброшено кроме двух галочек сетки), `step_run`:293 (порция нод по `RUN_SLICE` 12 мс на кадр; конец очереди — `finish_run`), `snapshot`:314 (граф + поля), `commit`:318, `save_project`:323, `load_project`:327, `undo`:336, `redo`:347, `restore`:358, `install`:365 (пересборка графа с размерами, восстановление полей через `restored_fields`:457, сообщения о пропущенных типах), `controls`:415. Тесты: 477+ (`frame`:481, `drag`:536, `size`:1171).

### `src/canvas/state.rs`
`MIN_ZOOM`/`MAX_ZOOM`/`GRID_STEP_MM`:5-7 (шаг сетки взят из `Node::GRID_STEP`), `snap`:9 (округление к шагу сетки), `Run`:14 (`order` + `cursor`; `new`:20, `done`:24, `progress`:28, `advance`:32), `DragMode`:40 (`None`/`Pan`/`MoveNodes`/`ResizeNode` (нода, ручка, стартовая точка и стартовые границы)/`Select`/`NewLink`), `is_idle`:65, `selection_box`:69 (мировой прямоугольник рамки), `CanvasState`:83 (`run`, `run_started`, `last_ms`, `snap_position`, `snap_size`, `hovered_handle` — пара `(NodeId, Handle)`), `zoom_on_position`:130, `zoom_in`/`zoom_out`:137/141, `center_view`:145, `world_tolerance`:150, `is_selected`:154, `is_running`:158, `start_run`:162 (засечка времени), `finish_run`:167 (снимает проход и запоминает `last_ms`), `elapsed_ms`:175 (идущий проход — живое время, покой — последнее), `selected_ids`:182, `select_only`:186, `toggle`:191, `has_selection`:199.

### `src/canvas/input.rs`
`handle_interaction`:10 (hover, скролл-зум, ЛКМ, Del/Backspace, история; `overlays` — клики по полям не двигают ноду; снимок берётся вместе с `engine.fields()`), `snapshot`:128 (строка проекта на текущий граф и поля), `source_path`:132, `script_of`:141, `open_source`:145, `open_node_source`:152, `launch`:163 (**абсолютный путь в системный редактор**: `cmd /c start "" <файл>`, запуск только для существующего файла), `node_menu`:174 (ПКМ: исходник/удалить, добавить, список нод), `begin_drag`:277 (**порт раньше ручки** → порт → ручка размера → нода → связь → рамка выделения), `finish_drag`:349 (связь + выбор всего, что попало в рамку), `apply_drag`:381 (сдвиг всех выделенных, размер ноды по ручке; обе ветки умеют привязку к сетке), `remove_selection`:431, `update_cursor`:441, `resize_cursor`:465 (стрелка по направлению ручки: `ResizeNwSe`/`ResizeNeSw`/`ResizeHorizontal`/`ResizeVertical`).
История: снимок берётся один раз на кадр с вводом, перемещение нод копит «до» в `state.pending` и пишет один шаг на отпускание кнопки.

### `src/canvas/draw.rs`
Цвета:12-23 (`NODE_HIGHLIGHT`:15), `render_background`:25, `render_graph`:31 (связи, протяжка, видимые ноды, рамка), `render_readout`:91 (строка из `t!("readout")`), `render_messages`:140, `draw_selection_box`:161, `draw_link`:180, `draw_node`:198 (тело → заголовок → время ноды справа на уровне заголовка → ручки → **порты последними, поверх ручек**), `draw_handle`:310 (квадрат в центре ручки: 6 px на углах, 5 px на гранях, 9 px под курсором; углы видны всегда приглушённо, все восемь — у выделенной ноды, ярче всего под курсором), `draw_grid`:354 (пропуск при шаге < 4 px и при > 4000 линий), `draw_axes`:395.

### `src/canvas/widgets.rs`
`Placement`:15, `layout`:19, `draw`:36, `body_area`:65 (полоса тела — от низа полосы портов до `FOOTER`), `stack`:81, `row`:112, `draw_element`:143 (диспетчер; `text_input`/`number_input`/`file_input` — подложка, текст рисует egui), `draw_image`:203 (путь → `get`, байты → `get_bytes`), `placeholder`:239. Все шрифты идут через `transform::font_px`.

### `src/canvas/textures.rs`
`MAX_BYTES`/`MAX_SIDE`:9/10, `Decoded`:12, `Entry`:14, `Textures`:21 (кэш + `pending` + канал), `new`:29, `poll`:41 (забрать готовые декоды и загрузить в GPU), `clear`:62 (сброс кэша при закрытии проекта), `loaded`/`settled`/`entry`:70/76/81 (только тесты), `get`:87 (кэш по пути и mtime, иначе задача в `rayon::spawn` и `None`), `get_bytes`:110 (то же для байтов; ключ — отпечаток содержимого, повторный вызов ничего не пересчитывает), `resolve`:130, `bytes_key`:145, `decode`:156, `decode_bytes`:172 (общий разбор для файла и памяти). Тесты: 196+.

### `src/canvas/palette.rs`
`render`:5 — фильтр по имени/категории, иначе меню по категориям; возвращает выбранный `KindId`.

### `src/canvas/transform.rs`
`MIN_TEXT_PX`:1 (6), `MAX_TEXT_PX`:2 (64), `SIZE_STEP`:3 (0.5 px), `font_px`:5 (`Some` при `size*scale >= 6`, иначе `None`; сверху обрезка до 64 px, размер кратен 0.5 px — текст тянется за зумом без скачков, а кэш глифов не растёт на каждый пиксель зума), `CanvasTransform`:15, `new`:22, `to_screen`:33, `to_world`:40. Тесты: 48+.

### `src/project.rs`
`EXTENSION`:10 (`nodera`), `HEADER`:11 (`nodera|1`), `Fields`:13 (карта «нода → ключ → значение»), `SavedNode`:16 (с `size`), `SavedLink`:24, `SavedField`:32, `Project`:39, `save`:45, `to_string`:56 (снимки для истории; строки `node|id|kind|x|y|w|h` и `field|id|key|value`), `load`:104, `parse`:109 (разбор строки, ошибки с номером; принимает и старый `node|id|kind|x|y` — размер по умолчанию), `parse_number`:175, `escape`:187/`unescape`:203 (значение не ломает формат: `\|`, `\\`, `\n`, `\r`), `create_parent`:225. Тесты: 232+.

### `src/graph.rs`
`NodeId`:4, `PortKind`:7, `PortRef`:13, `Link`:20, `Handle`:26 — восемь ручек (`TopLeft`/`Top`/`TopRight`/`Right`/`BottomRight`/`Bottom`/`BottomLeft`/`Left`), `ALL`:38 (порядок обхода: сначала углы, потом края), `west`/`east`/`north`/`south`:49/53/57/61 (какие грани тянет ручка), `Node`:66 — поле `size`:71 (заданный пользователем размер, `(0, 0)` = по содержимому), константы `DEFAULT_WIDTH`/`MIN_WIDTH`/`HEADER_HEIGHT`/`PORT_ROW`/`FOOTER`/`GRID_STEP`:78-83, `default_size`:85, `body`:74, `rows`:89, `content_height`:93 (высота по портам и телу), `width`:97 (`max(MIN_WIDTH, size.0)`), `height`:101 (`max(content_height, size.1)`), `resize`:105 (клампы: ширина ≥ `MIN_WIDTH`, высота ≥ содержимого; через него идут и `add_node`, и загрузка проекта), `bounds`:112, `port_count`:117, `port_label`:124, `port_position`:132 (**полоса портов под заголовком**: `max_y - HEADER_HEIGHT - (index + 0.5) * PORT_ROW`, индекс 0 у заголовка; центр сдвинут внутрь на `PORT_RADIUS`, поэтому кружок целиком в ноде), `handle_box`:143 (полоса `reach` вдоль грани либо квадрат в углу), `resize_from`:162 (**протяжка ручки**: стартовые `bounds` + мировой сдвиг; `start.3` — верх, `start.1` — низ, поэтому нижняя грань растёт при движении мыши вниз, а `snap` округляет уже итоговую ширину/высоту до `GRID_STEP`).
`PORT_RADIUS`:204, `HANDLE_REACH`:205, `Graph`:207 — `add_node`:228 (с размером), `node`:243, `node_mut`:247, `restore_node`:251, `push_node`:266 (общий конструктор с клампом размера), `bring_to_front`:293, `remove_node`:300, `connect`:305, `link`:323, `link_endpoints`:338, `node_at`:344, `handle_at`:352 (возвращает `(NodeId, Handle)`), `port_at`:361, `link_at`:382.
Свободные: `link_points`:392, `bezier_point`:397, приватные `contains`:406, `distance`:410, `distance_to_segment`:414, `distance_to_link`:426. Тесты: 440+.

### `src/nodes.rs`
`KindId`:7, `NodeKind`:10 (+`matches`:20), `KindSpec`:26 (+`new`:35), `NodeRegistry`:46 — `empty`:58, `with_builtins`:65 (10 builtin-типов), `register`:80, `register_or_update`:96, `remove_scripted`:108, `sync_instances`:115, `kind`:139, `id_of`:143, `grouped`:150, `matching`:160, `instantiate`:167.

### `src/elements.rs`
Константы `GAP`/`PAD`/`DEFAULT_TEXT_SIZE`/`DEFAULT_IMAGE_HEIGHT`/`DEFAULT_SPACER`/`BAR_HEIGHT`:3-8, `INPUT_HEIGHT`:9, `UNKNOWN_HEIGHT`:10, `FILE_BUTTON_WIDTH`:11 (26), `LINE_SPACING`:13, `FileMode`:20 (`Open`/`Save`), `ImageSource`:26 (`Path`/`Bytes`) — источник картинки, `Element`:32 (`Text`/`Bar`/`Separator`/`Spacer`/`Image`/`Row`/`Column`/`TextInput`/`NumberInput`/`FileInput`/`Unknown`), `Element::height`:75, `height`:92, `stack_height`:100, `list_from_lua`:105, `from_lua`:119, `from_table`:130 (разбор по `type`, `file_input` читает `mode`), `image_source`:188 (поле `bytes` важнее `source`), `bytes_of`:201 (достаёт `Arc<Vec<u8>>` из userdata без копирования), `children`:211, `is_element`:220, `number`/`string`/`text_of`/`lua_text`:224/232/236/245, `parse_color`:256 (`#rgb`/`#rrggbb`), `digit`:278. Тесты: 281+.

### `src/luau.rs` (корень модуля `luau`)
Константы:26-34 (`SCAN_INTERVAL` 250 мс, `EVAL_INTERVAL` 100 мс, `MESSAGE_TTL` 10 с, `MAX_MESSAGES` 4, `MAX_LOGS` 500, `MAX_READ` 8 МБ), `pub use bytes::Bytes`:25, `pub use value::Value`:26, `LuauEngine`:45 — `new`:67 (интеррупт, `api::install`, `sandbox`), `script_count`:114, `messages`:118, `notify`:124, `report`:128, `logs`:132, `clear_logs`:140, `field`:144, `set_field`:148, `fields`:155 (карта для снимка проекта), `restore_fields`:159 (загрузка проекта: карта заменяется целиком, старые ключи исчезают), `lines`:164, `elements`:168, `duration`:172 (**время последнего `evaluate` ноды в мс**), `clear`:176 (**закрытие проекта**: `reset` + `fields` + `durations` + логи + сброс скана), `reset`:184, `scan`:195 (тик 250 мс), `begin_run`:254 (**начало прохода**: забыть пропавшие ноды, очистить `lines`/`elements`, вернуть топопорядок), `evaluate_node`:263 (**одна нода**: входы, `evaluate`, `ui`, `store`, замер времени), `evaluate`:284 (весь проход разом — только тесты), `refresh_ui`:294 (**тик только `ui`, без `evaluate`** — тела нод живут, когда граф не запущен), `callbacks`:314, `store`:332, `gather_inputs`:355, `call_node`:369, `inputs_table`:413, `fields_table`:436, `call_ui`:460, `guarded`:489, `guarded_multi`:501, `forget_missing`:513, `notice`/`fail`/`push`:522-530, `prune_messages`:546, `trim_logs`:551 (обрезка лога), `now_ms`:558. Тесты: 565+.

### `src/luau/value.rs`
`Value`:7 — `Nil`/`Bool`/`Number`/`Text`/`Bytes`, `from_lua`:15 (userdata `Bytes` → `Value::Bytes`), `to_lua`:32 (`create_userdata` — только он подключает метатаблицу с `__len`/`__index`). Единственное, что пересекает границу Lua ↔ Rust.

### `src/luau/bytes.rs`
`Bytes`:6 (обёртка над `Arc<Vec<u8>>` — клонирование значения бесплатно), `new`:9, `len`:13, `UserData for Bytes`:18 (`__len` — длина, `__index` — байт по номеру с 1 или размер по именам `size`/`count`/`len`/`length`, `__tostring` — `<bytes:N>`), `index_of`:30, `size_of`:44, `byte_at`:48 (номер меньше 1 или больше длины → `nil`). Тесты: 58+.

### `src/luau/script.rs`
`Stamp`:11 (`read`:17 — mtime+размер), `Script`:26 (`init`/`evaluate`/`ui`), `LuauEngine::load_script`:33 (исполняет файл, читает `name`/`category`/`inputs`/`outputs`), `field`:71, `script_files`:77 (каталог без рекурсии, только `*.luau`, пути приводятся к абсолютным через `absolute`:93 — по ним потом открывается исходник), `file_stem`:103.

### `src/luau/api.rs`
`install`:9 — `print` пишет в общий лог, `nodera` = `read_file`:23, `read_bytes`:28 (байты отдаются userdata `Bytes`, ошибка — вторым значением), `write_file`:40, `file_exists`:46; `value_text`:58.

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
  CVanvas::ui                                                        canvas/mod.rs:88
    1. engine.scan(...)                                              luau.rs:195 (не чаще 250 мс)
    2. engine.step_run(...) при проходе, иначе engine.refresh_ui(...) canvas/mod.rs:293 / luau.rs:294 (не чаще 100 мс)
    3. textures.poll(ctx)                                            textures.rs:41
    4. field_placements + sync_bodies                                canvas/mod.rs:141/261
    5. draw::render_background                                       draw.rs:25
    6. input::handle_interaction (overlays = поля, история, поля ввода) input.rs:10
    7. draw::render_graph → widgets::draw                            draw.rs:31 / widgets.rs:36
    8. draw::render_readout + messages                               draw.rs:91
    9. render_fields: TextEdit и кнопка файла поверх тела             canvas/mod.rs:182
   10. controls (панель `+ node`, зум)                               canvas/mod.rs:415
  окно консоли (после панелей, иначе egui его не рисует)              ui/windows/console.rs:6

`Play` сбрасывает значения (`engine.reset`), ставит засечку (`state.start_run`) и заводит
проход `Run { order, cursor }`; кадр считает ноды из очереди порциями по 12 мс
(`canvas/mod.rs:293`), поэтому окно живо и `Stop` успевает снять остаток. Когда очередь
пуста, `finish_run` снимает `run` и кладёт в `last_ms` время прохода; кадр снова зовёт только
`refresh_ui` — тела и поля нод живут, значения стоят. `play()` дополнительно делает первый
шаг сразу, не дожидаясь кадра. `File → Close` (`app.rs:113`) чистит граф, историю, значения,
время, поля, логи и текстуры, оставляя только галочки сетки.
```

Владелец состояния — `NoderaApp` (путь проекта, флаг консоли) и `CVanvas`: `CanvasState` (UI и таймер прохода), `Graph` (данные), `NodeRegistry` (типы), `LuauEngine` (значения, элементы, `fields`, время нод, сообщения, логи), `Textures` (кэш картинок), `History` (снимки проекта). `Graph` не знает про Luau; в отрисовку идут сообщения (`engine.messages`), элементы тела (`engine.elements`), время ноды (`engine.duration`) и значения полей (`engine.field`).

## Контракт нод

`nodes/<имя>.luau` возвращает таблицу: `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`, `ui`. Подробности — `nodes/README.md`.

- `inputs` в `evaluate` и `ui` — таблица по именам портов, неподключённый вход = `nil`.
- `state` — значение из `init`, живёт до удаления ноды, переживает перезагрузку скрипта.
- `fields` — третий аргумент: введённые пользователем значения полей (строки), переживают `Stop`.
- Возврат `evaluate` — таблица по именам выходов либо значения по порядку (`return a, b`).
- Возврат `ui` — список элементов тела: `text`, `bar`, `separator`, `spacer`, `image`, `row`, `column`, `text_input`, `number_input`, `file_input`; неизвестный `type` рисуется плейсхолдером.
- `file_input` (`key`, `value`, `mode = "open" | "save"`) рисует ту же строку ввода плюс кнопку `…` справа: она открывает нативный диалог и кладёт путь в `fields[key]`. Кнопка появляется, если поле шире 42 px. Поле показывается всегда, в том числе когда порт подключён (значение связи имеет приоритет в `evaluate`, `fields` — запасной вариант).
- Нода без `evaluate` — транзит: вход `i` → выход `i`; `ui` работает и без `evaluate`.
- Ошибка скрипта не ломает ноду: остаётся последняя рабочая версия, текст ошибки — в левом нижнем углу канваса.
- `print(...)` из скрипта попадает в **View → Console**; там же сообщения движка.

### Файловый API (в песочнице, вместо `io`)

- `nodera.read_file(path)` → `text, err`
- `nodera.write_file(path, text)` → `ok, err`
- `nodera.file_exists(path)` → `bool`
- Путь абсолютный берётся как есть, относительный — от текущего каталога запуска; `..` разрешён. Чтение ограничено 8 МБ (`luau/io.rs:25`).

| Скрипт | Тип | Категория | Входы | Выходы |
| --- | --- | --- | --- | --- |
| `nodes/add.luau` | Add | Math | a, b | result |
| `nodes/multiply.luau` | Multiply | Math | a, b | result |
| `nodes/clamp.luau` | Clamp | Math | value, low, high | result |
| `nodes/sine.luau` | Sine | Math | degrees | value |
| `nodes/source.luau` | Source | Input | — | value, value2, value2 |
| `nodes/counter.luau` | Counter | Utility | step | count |
| `nodes/output.luau` | Output | Output | value | — |
| `nodes/preview.luau` | Preview | Output | value | — |
| `nodes/print.luau` | Print | Output | value | — |
| `nodes/text_input.luau` | Text Input | Input | — | text |
| `nodes/number_input.luau` | Number Input | Input | — | value |
| `nodes/file_read.luau` | Read File | File | path | text, ok |
| `nodes/file_write.luau` | Write File | File | path, text | ok |

Builtin-типы без скрипта (`nodes.rs:65`): `Source`, `Number`, `String`, `Add`, `Subtract`, `Multiply`, `Divide`, `Clamp`, `Output`, `Print`. Скрипты с тем же `name` перетирают builtin через `register_or_update`.

`ui` объявлен у `output.luau`, `preview.luau`, `text_input.luau`, `number_input.luau`, `file_read.luau`, `file_write.luau`.

## Горячие клавиши

| Клавиши | Действие | Где |
| --- | --- | --- |
| `Ctrl+O` | Открыть проект (нативный диалог) | `app.rs:19`/`107` |
| `Ctrl+W` | Закрыть проект и очистить память | `app.rs:20`/`113` |
| `Ctrl+S` | Сохранить (в текущий файл или диалог) | `app.rs:17`/`122` |
| `Ctrl+Shift+S` | Сохранить как | `app.rs:18`/`139` |
| `Ctrl+Z` | Отменить | `app.rs:21`/`336` |
| `Ctrl+Y`, `Ctrl+Shift+Z` | Вернуть | `app.rs:23`/`347` |
| `Delete`, `Backspace` | Удалить выделенное | `input.rs:76` |
| колесо | Зум к курсору | `input.rs:33` |
| СКМ + перетаскивание | Пан | `input.rs:63` |
| ПКМ | Меню ноды / палитра | `input.rs:176` |
| двойной ЛКМ | Открыть исходник ноды | `input.rs:29` |

## Инварианты

- `Play` — один проход: `engine.reset()` обнуляет значения и состояние `init`, затем `start_run` ставит засечку и заводится `Run { order, cursor }` (топопорядок), и кадр считает очередь порциями по 12 мс (`canvas/mod.rs:267`/`293`, `luau.rs:254`). Проход кончился — `finish_run` снимает `run` и запоминает время, дальше только `refresh_ui`. `Stop` просто снимает `run`: остаток очереди не считается, значения остаются (`canvas/mod.rs:276`). Вечного счёта в кадре нет, `Pause` убран.
- `Run` живёт в `state.rs:14`; кнопки транспорта — моментальные (подсветка только под курсором), ход прохода показывает `ui/bottom/status.rs:10` (`running N/M`, в покое `idle`) и рядом время в мс (`state.rs:175`).
- Время считается на двух уровнях: полное — `run_started`/`last_ms` в `CanvasState` (`state.rs:162`/`167`), по ноде — `durations` в движке, замер в `evaluate_node` (`luau.rs:263`). Нода рисует своё время в правом верхнем углу заголовка (`draw.rs:198`), `Play` обнуляет оба (`luau.rs:174`), `Stop` оставляет.
- Размер ноды задаёт пользователь: `size` (`graph.rs:71`) — пол, а не потолок, поэтому `width()` ≥ `MIN_WIDTH`, `height()` ≥ `content_height()` (порты + тело + заголовок), `resize` клампит оба (`graph.rs:105`). Тело растёт по элементам, нода — по протяжке за ручку.
- Ручки размера — восемь штук: четыре угла и четыре середины граней (`graph.rs:26`), `handle_box` даёт полосу `HANDLE_REACH` (12 px) вдоль грани или квадрат в углу (`graph.rs:143`). Ловятся раньше порта и ноды (`input.rs:275`), курсор — по направлению ручки (`input.rs:465`). Знак сдвига берётся из мировых координат (ось Y вверх), поэтому тяга вниз увеличивает высоту, а вверх — уменьшает (`graph.rs:162`). Углы нарисованы всегда (`draw.rs:310`), поэтому ручку видно и без выделения; протяжка — один шаг истории, как перемещение (`input.rs:379`, `state.pending`).
- Привязка к сетке — два независимых флага: `snap_position` (перемещение) и `snap_size` (размер), галочки в меню `View` (`ui/top/view.rs:6`), округление к `GRID_STEP_MM` = 10 (`state.rs:9`).
- Порты лежат в полосе **под заголовком**: `[max_y - HEADER_HEIGHT - rows*PORT_ROW, max_y - HEADER_HEIGHT]`, индекс 0 — верхний ряд (`graph.rs:132`), центр сдвинут внутрь ноды на `PORT_RADIUS`, поэтому кружок не пересекает рамку; тело ноды начинается под полосой портов (`canvas/widgets.rs:65`). Порты не пересекаются с заголовком, а рисуются последними — поверх ручек размера (`draw.rs:279`), и в hover порт проверяется раньше ручки (`input.rs:39`/`277`), поэтому кружок всегда ловит мышь. Время ноды — справа на линии заголовка (`draw.rs:198`). Закреплено тестами `graph.rs:621`/`653` и `canvas/mod.rs:764`.
- Кнопка (`ui/widgets.rs:19`) сама рисует фон: обычный, `BUTTON_BG_HOVER` при наведении и `BUTTON_BG_PRESSED`, пока кнопка удерживается. Постоянно «нажатой» кнопки нет ни у транспорта, ни в меню; подсветка пунктов меню — только при наведении (`ui/widgets.rs:62`).
- Выделение — список `NodeId` (`state.rs:94`). ЛКМ по пустому месту тянет рамку и добавляет всё, что в неё попало (`input.rs:337`); Shift добавляет к списку (`input.rs:308`).
- Если нода уже выделена, перетаскивание двигает **все** выделенные: `begin_drag` запоминает стартовые позиции, `apply_drag` двигает их одним сдвигом (`input.rs:275`/`379`).
- История — снимки текста проекта. Снимок берётся один раз за кадр, где вообще есть ввод; перемещение нод копит состояние «до» в `state.pending` и пишет один шаг на отпускание кнопки, поэтому перетаскивание отменяется одним `Ctrl+Z`. Лимит 128 шагов (`history.rs:1`).
- Загрузка проекта пишет шаг истории, поэтому открытие файла тоже отменяется.
- `evaluate` исполняется в UI-потоке, бюджет 50 мс на вызов (`luau.rs:29`, `guarded`:479).
- Результаты (`engine.lines`) в ноде не рисуются, хранятся для будущего вывода.
- Высота тела ноды = `elements::height` её элементов, пересчитывается каждый кадр в `sync_bodies` (`canvas/mod.rs:261`), поэтому `bounds`, `port_position` и hit-testing учитывают элементы автоматически.
- `ui` вызывается в тике (`luau.rs:460`): при игре — после `evaluate` (`luau.rs:263`), в покое — отдельным `refresh_ui` (`luau.rs:294`). Поэтому поле ввода у только что поставленной ноды видно сразу, до первого `Play`. Во время отрисовки Lua не исполняется.
- Поля ввода рисуются egui поверх тела (`canvas/mod.rs:182`), их прямоугольники те же, что и у элементов (`widgets.rs:19`); клик по полю не двигает ноду (`input.rs:10`, `overlays`).
- Элементы живут и в покое: `refresh_ui` (`luau.rs:294`) перерисовывает тела каждый кадр, значения при этом стоят. `Stop` значения не трогает, `fields` сохраняются и при `Play`, и при `Stop`.
- Текст нод тянется за зумом: снизу 6 px (ниже — не рисуется), сверху 64 px, размер кратен 0.5 px (`transform.rs:5`) — без округления до целого текст не прыгает при зуме, а шаг 0.5 px не даёт кэшу глифов расти на каждый шаг зума. Дополнительно у всего приложения выключено `round_text_to_pixels` (`app.rs:52`), поэтому подпись не дрожит относительно ноды при панорамировании.
- Сетка пропускается, если шаг меньше 4 px или линий больше 4000 (`draw.rs:354`); ноды вне экрана не рисуются (`draw.rs:66`).
- Картинки декодятся в пуле `rayon`, а не в UI-потоке: `get` (путь) и `get_bytes` (память) ставят задачу и возвращают `None` (рисуется плейсхолдер), `poll` забирает результат и грузит текстуру. Кэш — по пути и mtime либо по отпечатку содержимого; лимиты 16 МБ и 4096 px, провал запоминается до изменения источника (`textures.rs:87`/`110`).
- Текст интерфейса берётся из `locales/en.yml` через `t!`; отсутствующий ключ макрос вернёт сам ключ, а `log-miss-tr` напишет предупреждение через `log`.
- Скан скриптов — 250 мс, TTL сообщения — 10 с, максимум 4 сообщения, лог консоли — до 500 строк.
- Песочница Luau включена (`luau.rs:105`); доступны `print`, `math`, `string`, `table`, `typeof` и безопасный набор, плюс таблица `nodera` (файлы).
- Поля ввода едут и в проекте, и в истории: строки `field|id|key|value` (`project.rs:56`/`109`, экранирование `escape`/`unescape`), снимок берёт `engine.fields()` (`canvas/mod.rs:314`), возврат — `install` (`canvas/mod.rs:365` + `restored_fields:457`). Загрузка заменяет карту полей целиком, поэтому значения прежнего проекта не липнут к новым нодам. Набор в поле по-прежнему не пишет шаг истории на каждую букву.
- Массив байтов: `nodera.read_bytes` → `Value::Bytes` (`luau/io.rs:44`, `luau.rs:155`), по связям едет `Arc`, в Lua это userdata `Bytes` с `#data`, `data[i]` и `data.size` (`luau/bytes.rs:18`). Создавать её можно только через `create_userdata` — `create_any_userdata` оставляет пустую метатаблицу без метаметодов.
- Картинка из памяти: `{ type = "image", bytes = ... }` → `ImageSource::Bytes` (`elements.rs:26`/`188`) → `Textures::get_bytes` (`textures.rs:110`), кэш по отпечатку содержимого; путь остаётся вариантом по умолчанию. Пока декод идёт, рисуется плейсхолдер `no image`.
- Проект — текстовый файл `*.nodera` с заголовком `nodera|1`; строка ноды `node|id|kind|x|y|w|h` (старая, без `w`/`h`, читается с размером по умолчанию); тип берётся по имени, неизвестный тип пропускается с сообщением (`canvas/mod.rs:365`).
- `File → Close` (`app.rs:113`) возвращает редактор в стартовое состояние: пустой граф, пустая история, сброшенные значения, время, поля, логи и текстуры (`canvas/mod.rs:280`, `luau.rs:176`, `textures.rs:62`); `project` обнуляется. Галочки сетки переживают закрытие.
- Горячая перезагрузка: тип обновляется по `name`, инстансы сохраняют id, порты синхронизируются, связи с исчезнувшими портами удаляются (`nodes.rs:115`).
- Связь допустима только выход → вход, не сам с собой; на входе остаётся последняя связь (`graph.rs:305`).
- Нативные диалоги (`rfd`) исполняются в UI-потоке и переживают COM: winit инициализирует апартамент до старта eframe, а `rfd` вызывает `CoInitializeEx` повторно и получает `S_FALSE`.

## Индекс задач

- Добавить тип ноды на Rust → `nodes.rs:65`; на Luau → новый файл в `nodes/` + `nodes/README.md`.
- Новая строка интерфейса → ключ в `locales/en.yml` + `t!("...")` на месте.
- Порты, размеры и hit-testing ноды → `graph.rs:66`/`143`/`352`/`361`/`382`.
- Связи и их геометрия → `graph.rs:305`/`338`/`392`.
- ПКМ-меню и палитра → `input.rs:174`, `palette.rs:5`.
- Открыть исходник ноды (ПКМ или двойной клик) → `input.rs:145`/`152`/`163`, пути → `luau/script.rs:93`.
- Отрисовка ноды → `draw.rs:198`, ручки размера → `draw.rs:310`, время ноды → `draw.rs:198`.
- Пересчёт, порядок, ошибки Luau → `luau.rs:254`/`253`/`refresh_ui:284`/`luau/graph.rs:56`/`luau/script.rs:33`.
- Время выполнения: замер → `luau.rs:263`, хранение → `luau.rs:172`, общий таймер → `state.rs:162`/`175`, показ → `ui/bottom/status.rs:10` и `draw.rs:198`.
- Закрытие проекта → `app.rs:113`, очистка → `canvas/mod.rs:280` + `luau.rs:176` + `textures.rs:62`.
- Поля ввода: схема → `elements.rs:32`, раскладка → `widgets.rs:19`, отрисовка → `canvas/mod.rs:182`, значения → `luau.rs:144`/`436`.
- Поле с кнопкой выбора файла → `elements.rs:20` (`FileMode`), `nodes/file_read.luau`, отрисовка `canvas/mod.rs:182`.
- Консоль: логи → `luau.rs:132`/`luau/api.rs:9`, окно → `ui/windows/console.rs:6`.
- Сохранение/открытие проекта: формат → `project.rs:45`/`104` (включая строки полей), нативный диалог → `ui/dialog/mod.rs:20`/`28`, применение → `canvas/mod.rs:327`/`365`.
- Массив байтов и картинка из памяти → `luau/bytes.rs`, `luau/io.rs:44`, `elements.rs:26`/`188`, `textures.rs:110`, ноды `nodes/read_bytes.luau` и `nodes/view_image.luau`.
- Отмена и возврат → `history.rs:14`, снимки → `canvas/mod.rs:314`/`318`, клавиши → `app.rs:159`.
- Горячие клавиши → `app.rs:11-28`/`159`, подсказки в меню → `ui/widgets.rs:62`.
- Выделение рамкой и массовое перемещение → `input.rs:277`/`349`/`381`, отрисовка рамки → `draw.rs:161`.
- Размер ноды: данные и клампы → `graph.rs:105`, ручки → `graph.rs:26`/`143`/`352`, протяжка → `graph.rs:162`/`input.rs:379`, отрисовка → `draw.rs:310`, курсор → `input.rs:465`.
- Привязка к сетке: галочки → `ui/top/view.rs:6`, флаги → `state.rs:83`, округление → `state.rs:9`, применение → `input.rs:379` и `graph.rs:162`.
- Текст, тянущийся за зумом → `transform.rs:5`, применение → `draw.rs:198`, `widgets.rs:143`, `canvas/mod.rs:182`.
- Производительность картинок → `textures.rs:41`/`87`/`110`/`172`.
- Верхняя панель `File`/`View` → `ui/top/*`, нижняя → `ui/bottom/*` (+ `status.rs` — индикатор прохода и время).
- Стиль кнопок → `ui/widgets.rs:19`/`108` (40×25, радиус 3, шрифт 12, hover и press).
- Высота ноды и позиции портов → `graph.rs:93`/`132`, тело ноды → `graph.rs:74`, `canvas/mod.rs:261`.
- Кастомные элементы ноды: схема и высота → `elements.rs:32`/`92`, раскладка → `widgets.rs:19`, пример → `nodes/preview.luau`.
- Картинки: кэш, байты и резолв пути → `textures.rs:87`/`110`/`130`, лимиты и декод → `textures.rs:172`.
- Хук `ui` в движке → `luau.rs:460`/`luau/script.rs:33`, вызов в тике → `luau.rs:263`/`284`.
- Новый модуль движка → файл в `src/luau/` + `mod` в `src/luau.rs:1-5`.
