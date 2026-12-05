# Карта проекта Nodera

Ручной документ для быстрого входа ИИ и человека. Обновляй при добавлении/переименовании файлов, портов нод и публичного API.

Срез: 2026-12-05, `cargo test` — 16 тестов проходят.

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
| `src/main.rs` | 49 | 0.4k | Точка входа eframe: окно, фон, порядок `logic`/`ui`. |
| `src/graph.rs` | 359 | 3.2k | Чистые данные графа: ноды, порты, связи, hit-testing, геометрия безье. Luau и UI не знает. |
| `src/nodes.rs` | 179 | 1.4k | Реестр типов нод: `KindId`, спеки, upsert/удаление, синхронизация инстансов с типами. |
| `src/luau.rs` | 583 | 4.9k | Движок Luau: скан `nodes/`, hot reload, топологический пересчёт, песочница, бюджет времени, сообщения. |
| `src/canvas/mod.rs` | 194 | 1.7k | Сборка канваса: демо-граф, кадр `scan → evaluate → draw`, нижняя панель, тесты кадра. |
| `src/canvas/state.rs` | 70 | 0.5k | Состояние UI: зум, пан, drag, выделение, hover, меню, фильтр палитры. |
| `src/canvas/input.rs` | 205 | 1.8k | Интеракция: hover, drag нод, связи портов, удаление, ПКМ-меню. |
| `src/canvas/draw.rs` | 280 | 2.5k | Отрисовка: сетка, оси, связи, ноды, значения выходов, сообщения, readout. |
| `src/canvas/palette.rs` | 38 | 0.3k | UI палитры: фильтр и категории; используется ПКМ-меню и кнопкой `+ node`. |
| `src/canvas/transform.rs` | 29 | 0.2k | Мировые ↔ экранные координаты, ось Y вверх. |
| `nodes/README.md` | 34 | 0.8k | Контракт нод на Luau. |
| `nodes/*.luau` | 8-15 | <0.1k | 9 скриптов-нод. |

Итого `src` ≈ 1.9k строк, ≈ 17k токенов.

## API по модулям (имя:строка)

### `src/main.rs`
`WINDOW_BG`:8, `NoderaApp::new`:16, `App::logic`:25 (одноразовое центрирование окна), `App::ui`:34, `App::clear_color`:40, `main`:45.

### `src/graph.rs`
`NodeId`:4, `PortKind`:7, `PortRef`:13, `Link`:20, `Node`:25 — константы `WIDTH`/`HEADER_HEIGHT`/`PORT_ROW`/`VALUE_ROW`/`FOOTER`:35-39, `rows`:41, `value_rows`:45, `height`:53, `bounds`:60, `port_count`:65, `port_label`:72, `port_position`:80.
`PORT_RADIUS`:91, `Graph`:93 — `add_node`:114, `node`:137, `node_mut`:141, `bring_to_front`:145, `remove_node`:152, `connect`:157, `link`:175, `link_endpoints`:190, `node_at`:196, `port_at`:204, `link_at`:225.
Свободные: `link_points`:235, `bezier_point`:240, приватные `contains`:249, `distance`:253, `distance_to_segment`:257, `distance_to_link`:269. Тесты: 286+.

### `src/nodes.rs`
`KindId`:7, `NodeKind`:10 (+`matches`:20), `KindSpec`:26 (+`new`:35), `NodeRegistry`:46 — `empty`:58, `with_builtins`:65 (10 builtin-типов), `register`:80, `register_or_update`:96 (upsert по `name`), `remove_scripted`:108, `sync_instances`:115 (титул/порты инстансов + прунинг связей), `kind`:139, `id_of`:143, `grouped`:150, `matching`:160, `instantiate`:167.

### `src/luau.rs`
`Value`:20 (`display`:28, `from_lua`:37, `to_lua`:48), `Stamp`:59 (`read`:65), `Script`:74, `Message`:79, `LuauEngine`:85 — `new`:100 (интеррупт + `sandbox`), `script_count`:137, `messages`:141, `lines`:147, `scan`:151 (тик 250 мс, upsert типов, удаление исчезнувших), `evaluate`:210 (тик 100 мс, топопорядок), `store`:242, `gather_inputs`:265, `call_node`:279, `guarded`:334, `guarded_multi`:346 (бюджет 50 мс), `load_script`:358, `forget_missing`:394, `notice`/`fail`/`push`/`prune_messages`:401-421.
Свободные: `field`:426, `outputs_from`:432, `outputs_from_table`:446, `evaluation_order`:480, `script_files`:530, `file_stem`:545, `now_ms`:552. Тесты: 560+.

### `src/canvas/mod.rs`
`CVanvas`:14 (state/graph/registry/engine), `new`:28 (builtins + `LuauEngine::new("nodes")` + демо-граф Source → Add → Output), `ui`:58 (кадр), `controls`:94 (панель `+ node`, зум, центрирование). Тесты: 136+.

### `src/canvas/state.rs`
`MIN_ZOOM`/`MAX_ZOOM`/`GRID_STEP_MM`:5-7, `DragMode`:10 (`None`/`Pan`/`MoveNode`/`NewLink`), `CanvasState`:24 (zoom, offset, rect, mouse_world, drag, selected, hovered_port, hovered_link, menu_open, menu_world, palette_filter), `zoom_on_position`:57, `zoom_in`/`zoom_out`:64/68, `center_view`:72, `world_tolerance`:77.

### `src/canvas/input.rs`
`handle_interaction`:8 (hover, скролл-зум, ЛКМ drag, Del/Backspace, курсор), `node_menu`:76 (ПКМ: удалить ноду, добавить, список нод), `begin_drag`:152 (порт → связь, нода → перенос, связь → удаление, иначе пан), `finish_drag`:189 (соединение с учётом направления портов), `apply_drag`:203, `update_cursor`:225.

### `src/canvas/draw.rs`
Палитра цветов:9-19, `render_background`:21, `render_graph`:27 (связи, черновик связи, ноды), `render_readout`:69 (координаты, счётчики, зум), `render_messages`:117, `draw_link`:138, `draw_node`:156, `draw_values`:238, `fit`:263, `draw_grid`:272, `draw_axes`:308.

### `src/canvas/palette.rs`
`render`:5 — фильтр по имени/категории, иначе меню по категориям; возвращает выбранный `KindId`.

### `src/canvas/transform.rs`
`CanvasTransform`:1, `new`:8 (offset = центр прямоугольника + пан), `to_screen`:19, `to_world`:26.

## Кадр

```
main::ui → NoderaApp::ui → CVanvas::ui                       canvas/mod.rs:58
  1. engine.scan(&mut registry, &mut graph, false)            luau.rs:151   (не чаще 250 мс)
  2. engine.evaluate(&graph, &registry, reloaded)             luau.rs:210   (не чаще 100 мс)
  3. draw::render_background                                  draw.rs:21
  4. input::handle_interaction                                input.rs:8
  5. draw::render_graph                                       draw.rs:27
  6. draw::render_readout + messages                          draw.rs:69
  7. controls (панель)                                        canvas/mod.rs:94
```

Владелец состояния — `CVanvas`: `CanvasState` (UI), `Graph` (данные), `NodeRegistry` (типы), `LuauEngine` (значения и сообщения). `Graph` не знает про Luau; `draw` читает значения через `engine.lines(node_id)`.

## Контракт нод

`nodes/<имя>.luau` возвращает таблицу: `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`. Подробности — `nodes/README.md`.

- `inputs` в `evaluate` — таблица по именам портов, неподключённый вход = `nil`.
- `state` — значение из `init`, живёт до удаления ноды, переживает перезагрузку скрипта.
- Возврат — таблица по именам выходов либо значения по порядку (`return a, b`).
- Нода без `evaluate` — транзит: вход `i` → выход `i`.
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
| `nodes/print.luau` | Print | Output | value | — |

Builtin-типы без скрипта (`nodes.rs:65`): `Source`, `Number`, `String`, `Add`, `Subtract`, `Multiply`, `Divide`, `Clamp`, `Output`, `Print`. Скрипты с тем же `name` перетирают builtin через `register_or_update`.

## Инварианты

- `evaluate` исполняется в UI-потоке, бюджет 50 мс на вызов (`luau.rs:16`, `guarded`:334).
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
- Демо-граф и панель управления → `canvas/mod.rs:28`/`94`.
