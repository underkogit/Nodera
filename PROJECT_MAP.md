# Карта проекта Nodera

Ручной документ для быстрого входа ИИ и человека. Обновляй при добавлении/переименовании файлов, портов нод и публичного API.

Срез: 2026-12-05, `cargo test` — 17 тестов проходят.

## Что это

Редактор нодовых графов на Rust (egui/eframe). Логика нод пишется на Luau (`mlua`, `luau` + `vendored`, песочница включена). Скрипты лежат в `nodes/*.luau` и подхватываются на лету.

## Как читать проект (экономия токенов)

- Токены файла = байты / 4, см. колонку ниже: решай по ней, читать целиком или диапазоном.
- Файл → строку: `read_range mode=lines start=N end=M`.
- Структура без чтения тела: `read_range mode=outline`.
- Поиск символа: `read_range mode=symbol`.
- Тесты живут в `mod tests` в конце модуля — для правок логики их читать не нужно.

## Стек и сборка

- Rust 2024, toolchain `stable-x86_64-pc-windows-msvc` (`rust-toolchain.toml`).
- Зависимости: `eframe`/`egui` 0.38, `mlua` 0.12.3 (features `luau`, `vendored`).
- Каталог сборки: `.build` (в `.gitignore`), релиз — `lto`, `strip`, `codegen-units = 1`.
- `cargo test` — 16 тестов (10 `graph`, 4 `luau`, 2 `canvas`).
- `cargo run` — окно 1280x800; скрипты читаются из `nodes` относительно текущего каталога запуска.

## Файлы

| Файл | Строк | ~Токенов | Назначение |
| --- | --- | --- | --- |
| `src/main.rs` | 74 | 0.6k | Точка входа eframe: окно, фон, верхняя панель `File`/`View`, нижняя панель транспорта, порядок `logic`/`ui`. |
| `src/ui.rs` | 19 | 0.2k | Стиль кнопок: 104×38, радиус 8, шрифт 16, цвета фона и текста. |
| `src/graph.rs` | 439 | 3.9k | Чистые данные графа: ноды, порты, связи, hit-testing, геометрия безье. Luau и UI не знает. |
| `src/nodes.rs` | 179 | 1.4k | Реестр типов нод: `KindId`, спеки, upsert/удаление, синхронизация инстансов с типами. |
| `src/elements.rs` | 308 | 2.6k | Схема кастомных элементов ноды: разбор из Luau, цвета, высота в мировых единицах. Про egui не знает. |
| `src/luau.rs` | 812 | 6.9k | Движок Luau: скан `nodes/`, hot reload, топологический пересчёт, песочница, бюджет времени, сообщения, `ui`-элементы, сброс. |
| `src/canvas/mod.rs` | 358 | 3.1k | Сборка канваса: демо-граф, режим воспроизведения, кадр `scan → evaluate → sync_bodies → draw`, транспорт, тесты кадра. |
| `src/canvas/state.rs` | 96 | 0.7k | Состояние UI: режим воспроизведения, зум, пан, drag, выделение, hover, меню, фильтр палитры. |
| `src/canvas/input.rs` | 243 | 2.1k | Интеракция: hover, drag нод, связи портов, удаление, ПКМ-меню. |
| `src/canvas/draw.rs` | 298 | 2.6k | Отрисовка: сетка, оси, связи, ноды, текст с масштабом ноды, вызов тела с элементами, сообщения, readout. |
| `src/canvas/widgets.rs` | 203 | 1.8k | Отрисовка элементов в теле ноды: `text`/`bar`/`separator`/`spacer`/`image`/`row`/`column`, клип по прямоугольнику ноды. |
| `src/canvas/textures.rs` | 144 | 1.3k | Кэш текстур: резолв пути, декод PNG/JPEG, лимиты, переиспользование по mtime. |
| `src/canvas/palette.rs` | 47 | 0.4k | UI палитры: фильтр и категории; используется ПКМ-меню и кнопкой `+ node`. |
| `src/canvas/transform.rs` | 32 | 0.3k | Мировые ↔ экранные координаты, ось Y вверх. |
| `nodes/README.md` | 93 | 1.9k | Контракт нод на Luau: поля, `ui`, типы элементов, картинки. |
| `nodes/*.luau` | 9-34 | <0.1k | 10 скриптов-нод. |
| `nodes/assets/logo.png` | — | — | Демо-картинка 128×128 для `preview.luau`. |

Итого `src` ≈ 3.3k строк, ≈ 28k токенов.

## API по модулям (имя:строка)

### `src/main.rs`
`WINDOW_BG`:9, `NoderaApp::new`:17, `App::logic`:26 (одноразовое центрирование окна), `App::ui`:35 (верхняя панель `File`/`View` на `ui::button`, нижняя панель транспорта, `CentralPanel` с канвасом), `App::clear_color`:56, `main`:61.

### `src/ui.rs`
`button`:9 — общий стиль кнопок: 104×38, радиус 8, шрифт 16; константы фона/активного фона/текста:3-7.

### `src/graph.rs`
`NodeId`:4, `PortKind`:7, `PortRef`:13, `Link`:20, `Node`:25 — константы `WIDTH`/`HEADER_HEIGHT`/`PORT_ROW`/`FOOTER`:36-39, `body`:32 (высота тела с элементами, ставит канвас), `rows`:41, `height`:45 (заголовок + тело + ряды портов + футер), `bounds`:49, `port_count`:54, `port_label`:61, `port_position`:69 (отсчёт вниз от заголовка).
`PORT_RADIUS`:80, `Graph`:82 — `add_node`:103, `node`:127, `node_mut`:131, `bring_to_front`:135, `remove_node`:142, `connect`:147, `link`:165, `link_endpoints`:180, `node_at`:186, `port_at`:194, `link_at`:215.
Свободные: `link_points`:225, `bezier_point`:230, приватные `contains`:239, `distance`:243, `distance_to_segment`:247, `distance_to_link`:259. Тесты: 276+.

### `src/nodes.rs`
`KindId`:7, `NodeKind`:10 (+`matches`:20), `KindSpec`:26 (+`new`:35), `NodeRegistry`:46 — `empty`:58, `with_builtins`:65 (10 builtin-типов), `register`:80, `register_or_update`:96 (upsert по `name`), `remove_scripted`:108, `sync_instances`:115 (титул/порты инстансов + прунинг связей), `kind`:139, `id_of`:143, `grouped`:150, `matching`:160, `instantiate`:167.

### `src/elements.rs`
Константы `GAP`/`PAD`/`DEFAULT_TEXT_SIZE`/`DEFAULT_IMAGE_HEIGHT`/`DEFAULT_SPACER`/`BAR_HEIGHT`/`UNKNOWN_HEIGHT`:3-9, `Element`:14 (`Text`/`Bar`/`Separator`/`Spacer`/`Image`/`Row`/`Column`/`Unknown`), `Element::height`:44 (в мировых единицах), `height`:58 (пустой список = 0, иначе `PAD`×2 + стопка), `stack_height`:66, `list_from_lua`:71 (список или одиночный элемент), `from_lua`:85, `from_table`:96 (разбор по `type`), `children`:138, `is_element`:147, `number`/`string`/`lua_text`:151-163, `parse_color`:174 (`#rgb`/`#rrggbb`), `digit`:196. Тесты: 201+.

### `src/luau.rs`
`Value`:21 (`from_lua`:29, `to_lua`:40), `Stamp`:51 (`read`:57), `Script`:66 (`init`/`evaluate`/`ui`:69), `Message`:72, `LuauEngine`:78 — `new`:94 (интеррупт + `sandbox`), `script_count`:132, `messages`:136, `lines`:143 (значения для будущего вывода, в ноде не рисуются), `elements`:147 (кастомные элементы ноды), `reset`:151 (очистка значений, элементов, состояния `init` и сообщений), `scan`:160 (тик 250 мс, upsert типов, удаление исчезнувших), `evaluate`:219 (тик 100 мс, топопорядок, `ui` зовётся после `evaluate`), `store`:257, `gather_inputs`:280, `call_node`:294, `inputs_table`:334, `call_ui`:357 (ошибка → сообщение `ui: …`, тело пустое), `guarded`:383, `guarded_multi`:395 (бюджет 50 мс), `load_script`:407 (читает поле `ui`), `forget_missing`:444, `notice`/`fail`/`push`/`prune_messages`:452-472.
Свободные: `field`:477, `outputs_from`:483, `outputs_from_table`:497, `evaluation_order`:531, `script_files`:581, `file_stem`:596, `now_ms`:603. Тесты: 610+.

### `src/canvas/mod.rs`
`CVanvas`:17 (state/graph/registry/engine/textures), `new`:32 (builtins + `LuauEngine::new("nodes")` + `Textures::new("nodes")` + демо-граф Source → Add → Output, логика не считается), `ui`:61 (кадр: `scan`, `evaluate` только при `Playing` + `request_repaint_after`, `sync_bodies`, отрисовка), `sync_bodies`:103 (высота тела каждой ноды из её элементов), `play`:109 (режим + немедленный пересчёт + `sync_bodies`), `pause`:115 (заморозка значений), `stop`:119 (режим `Stopped` + `engine.reset`), `transport`:124 (кнопки `ui::button`), `controls`:144 (панель `+ node`, зум, центрирование). Тесты: 187+ (`frame`:195 возвращает вывод кадра для проверки мешей).

### `src/canvas/state.rs`
`MIN_ZOOM`/`MAX_ZOOM`/`GRID_STEP_MM`:5-7, `Playback`:10 (`Stopped`/`Playing`/`Paused`, `is_playing`:18), `DragMode`:24 (`None`/`Pan`/`MoveNode`/`NewLink`), `CanvasState`:38 (playback, zoom, offset, rect, mouse_world, drag, selected, hovered_port, hovered_link, menu_open, menu_world, palette_filter), `zoom_on_position`:73, `zoom_in`/`zoom_out`:80/84, `center_view`:88, `world_tolerance`:93.

### `src/canvas/input.rs`
`handle_interaction`:8 (hover, скролл-зум, ЛКМ drag, Del/Backspace, курсор), `node_menu`:76 (ПКМ: удалить ноду, добавить, список нод), `begin_drag`:152 (порт → связь, нода → перенос, связь → удаление, иначе пан), `finish_drag`:189 (соединение с учётом направления портов), `apply_drag`:203, `update_cursor`:225.

### `src/canvas/draw.rs`
Цвета:11-20, `MIN_TEXT_PX`:21 (порог скрытия текста), `render_background`:23, `render_graph`:29 (связи, черновик связи, ноды; в `draw_node` передаются элементы движка и кэш текстур), `render_readout`:73 (координаты, счётчики, зум), `render_messages`:121, `draw_link`:142, `draw_node`:160 (шрифт = размер × зум, скрыт при < `MIN_TEXT_PX`; тело рисует `widgets::draw`:210), `draw_grid`:246, `draw_axes`:282.

### `src/canvas/widgets.rs`
`draw`:15 (тело ноды: клип по прямоугольнику ноды, фон, `stack`), `body_area`:37 (между заголовком и рядами портов), `stack`:53 (столбец с `GAP`), `draw_element`:76 (диспетчер по типу; неизвестный — серый плейсхолдер), `draw_row`:136 (дети поровну по ширине), `draw_image`:159 (пропорции, вписывание в ширину ноды), `placeholder`:190 (нет файла или битый файл).

### `src/canvas/textures.rs`
`Entry`:11 (handle, размер, mtime), `Textures`:17 — `new`:23, `get`:30 (кэш по пути и mtime; провал запоминается и не повторяется до смены mtime), `resolve`:59 (`source` как есть, затем относительно `nodes/`), `load`:74 (лимиты 16 МБ и 4096 px, декод PNG/JPEG, `load_texture`). Тесты: 97+.

### `src/canvas/palette.rs`
`render`:5 — фильтр по имени/категории, иначе меню по категориям; возвращает выбранный `KindId`.

### `src/canvas/transform.rs`
`CanvasTransform`:1, `new`:8 (offset = центр прямоугольника + пан), `to_screen`:19, `to_world`:26.

## Кадр

```
main::ui → NoderaApp::ui → CVanvas::ui                       canvas/mod.rs:61
  1. engine.scan(&mut registry, &mut graph, false)            luau.rs:160   (не чаще 250 мс, только регистрация типов)
  2. engine.evaluate(...) при Playback::Playing               luau.rs:219   (не чаще 100 мс; внутри тика — call_ui)
  3. sync_bodies: node.body = elements::height(...)           canvas/mod.rs:103
  4. draw::render_background                                  draw.rs:23
  5. input::handle_interaction                                input.rs:8
  6. draw::render_graph → widgets::draw в теле ноды           draw.rs:29 / widgets.rs:15
  7. draw::render_readout + messages                          draw.rs:73
  8. controls (панель)                                        canvas/mod.rs:144
```

Владелец состояния — `CVanvas`: `CanvasState` (UI), `Graph` (данные), `NodeRegistry` (типы), `LuauEngine` (значения, элементы, сообщения), `Textures` (кэш картинок). `Graph` не знает про Luau; из движка в отрисовку идут только сообщения (`engine.messages`) и элементы тела (`engine.elements`), значения портов (`engine.lines`) не рисуются.

## Контракт нод

`nodes/<имя>.luau` возвращает таблицу: `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`, `ui`. Подробности — `nodes/README.md`.

- `inputs` в `evaluate` и `ui` — таблица по именам портов, неподключённый вход = `nil`.
- `state` — значение из `init`, живёт до удаления ноды, переживает перезагрузку скрипта.
- Возврат `evaluate` — таблица по именам выходов либо значения по порядку (`return a, b`).
- Возврат `ui` — список элементов тела: `text`, `bar`, `separator`, `spacer`, `image`, `row`, `column`; неизвестный `type` рисуется плейсхолдером.
- Нода без `evaluate` — транзит: вход `i` → выход `i`; `ui` работает и без `evaluate`.
- Ошибка скрипта не ломает ноду: остаётся последняя рабочая версия, текст ошибки — в левом нижнем углу канваса.

| Скрипт | Тип | Категория | Входы | Выходы |
| --- | --- | --- | --- | --- |
| `nodes/add.luau` | Add | Math | a, b | result |
| `nodes/multiply.luau` | Multiply | Math | a, b | result |
| `nodes/clamp.luau` | Clamp | Math | value, low, high | result |
| `nodes/sine.luau` | Sine | Math | degrees | value |
| `nodes/source.luau` | Source | Input | — | value |
| `nodes/counter.luau` | Counter | Utility | step | count |
| `nodes/output.luau` | Output | Output | value | — |
| `nodes/preview.luau` | Preview | Output | value | — |
| `nodes/print.luau` | Print | Output | value | — |

Builtin-типы без скрипта (`nodes.rs:65`): `Source`, `Number`, `String`, `Add`, `Subtract`, `Multiply`, `Divide`, `Clamp`, `Output`, `Print`. Скрипты с тем же `name` перетирают builtin через `register_or_update`.

`ui` объявлен у `nodes/output.luau` (текст входного значения) и `nodes/preview.luau` (текст, `bar`, `separator`, `row` с `image` из `nodes/assets/logo.png`).

## Инварианты

- Логика нод считается только в `Playback::Playing` (`canvas/mod.rs:64-67`); `Pause` замораживает значения, `Stop` очищает значения и состояние `init` (`luau.rs:143`).
- Непрерывность цикла держит `request_repaint_after(EVAL_INTERVAL)` (`canvas/mod.rs:65`); в `Paused`/`Stopped` окно простаивает.
- Порты отсчитываются вниз от заголовка ноды (`graph.rs:68`), подписи портов не пересекаются с названием.
- `evaluate` исполняется в UI-потоке, бюджет 50 мс на вызов (`luau.rs:16`, `guarded`:334).
- Результаты (`engine.lines`) в ноде не рисуются, хранятся для будущего вывода.
- Высота тела ноды = `elements::height` её элементов, пересчитывается каждый кадр в `sync_bodies` (`canvas/mod.rs:103`), поэтому `bounds`, `port_position` и hit-testing учитывают элементы автоматически.
- `ui` вызывается раз в тик после `evaluate` (`luau.rs:219`); во время отрисовки Lua не исполняется — канвас рисует готовый список.
- Элементы живут только при `Playing`/`Paused`: `Stop` вызывает `engine.reset`, и тело схлопывается.
- Размеры элементов — в мировых единицах (как ширина ноды 170), масштабируются вместе с нодой; отрисовка обрезана прямоугольником ноды (`widgets.rs:30`).
- Картинка декодируется один раз и кэшируется по пути и mtime; лимиты 16 МБ и 4096 px, провал не повторяется до изменения файла (`textures.rs:30`).
- Неизвестный `type` элемента не ломает ноду: рисуется серый плейсхолдер (`widgets.rs:76`).
- Текст ноды масштабируется вместе с нодой (13 px заголовок, 11 px порты, умножаются на зум); при размере шрифта меньше `MIN_TEXT_PX` (6 px) внутри ноды не рисуется ничего (`draw.rs:149`).
- Скан скриптов — 250 мс, пересчёт графа — 100 мс, TTL сообщения — 10 с, максимум 4 сообщения.
- Песочница Luau включена (`luau.rs:130`); доступны `print`, `math`, `string`, `table`, `typeof` и безопасный набор.
- Горячая перезагрузка: тип обновляется по `name`, инстансы сохраняют id, порты синхронизируются, связи с исчезнувшими портами удаляются (`nodes.rs:115`).
- Связь допустима только выход → вход, не сам с собой; на входе остаётся последняя связь (`graph.rs:157`).

## Индекс задач

- Добавить тип ноды на Rust → `nodes.rs:65`; на Luau → новый файл в `nodes/` + `nodes/README.md`.
- Порты, размеры и hit-testing ноды → `graph.rs:25`/`80`/`196`/`204`.
- Связи и их геометрия → `graph.rs:157`/`190`/`235`.
- ПКМ-меню и палитра → `input.rs:76`, `palette.rs:5`.
- Отрисовка ноды и значений → `draw.rs:156`/`238`.
- Пересчёт, порядок, ошибки Luau → `luau.rs:210`/`480`/`358`.
- Зум, пан, координаты → `state.rs:57`/`77`, `transform.rs:19`/`26`.
- Демо-граф и панель управления → `canvas/mod.rs:28`/`123`.
- Воспроизведение логики (Play/Pause/Stop) → `canvas/mod.rs:89-121`, `state.rs:10`.
- Верхняя панель `File`/`View` → `main.rs:37` (пункты пока пустые).
- Стиль кнопок → `ui.rs:3-16` (104×38, радиус 8, шрифт 16).
- Текст нод и его масштаб → `draw.rs:149` (шрифт × зум, скрытие при < 6 px).
- Высота ноды и позиции портов → `graph.rs:45`/`69`, тело ноды → `graph.rs:32`, `canvas/mod.rs:103`.
- Кастомные элементы ноды: схема и высота → `elements.rs:14`/`58`, отрисовка → `widgets.rs:15`, пример → `nodes/preview.luau`.
- Картинки: кэш и резолв пути → `textures.rs:30`/`59`, лимиты и декод → `textures.rs:74`.
- Хук `ui` в движке → `luau.rs:357`/`407`, вызов в тике → `luau.rs:219`.
