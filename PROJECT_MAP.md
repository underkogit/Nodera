# Карта проекта Nodera

Ручной документ для быстрого входа ИИ и человека. Обновляй при добавлении/переименовании файлов, портов нод и публичного API.

Срез: 2026-12-05, `cargo test` — 48 тестов проходят.

## Что это

Редактор нодовых графов на Rust (egui/eframe). Логика нод пишется на Luau (`mlua`, `luau` + `vendored`, песочница включена). Скрипты лежат в `nodes/*.luau` и подхватываются на лету. Проекты сохраняются в `projects/*.nodera`.

## Как читать проект (экономия токенов)

- Токены файла = байты / 4, см. колонку ниже: решай по ней, читать целиком или диапазоном.
- Файл → строку: `read_range mode=lines start=N end=M`.
- Структура без чтения тела: `read_range mode=outline`.
- Поиск символа: `read_range mode=symbol`.
- Тесты живут в `mod tests` в конце модуля — для правок логики их читать не нужно.

## Стек и сборка

- Rust 2024, toolchain `stable-x86_64-pc-windows-msvc` (`rust-toolchain.toml`).
- Зависимости: `eframe`/`egui` 0.38, `mlua` 0.12.3 (features `luau`, `vendored`), `image` 0.25 (png, jpeg). Других крейтов нет — JSON и диалоги файлов свои.
- Каталог сборки: `.build` (в `.gitignore`), релиз — `lto`, `strip`, `codegen-units = 1`.
- `cargo test` — 48 тестов (14 `graph`, 10 `elements`, 9 `luau`, 6 `canvas`, 3 `textures`, 3 `project`, 1 `dialog`, 2 в `main`).
- `cargo run` — окно 1280x800; скрипты читаются из `nodes` относительно текущего каталога запуска.

## Файлы

| Файл | Строк | ~Токенов | Назначение |
| --- | --- | --- | --- |
| `src/main.rs` | 336 | 2.9k | Точка входа eframe: меню `File`/`View`, диалоги файлов, окно консоли, `App::draw`, тесты кадра приложения. |
| `src/ui.rs` | 56 | 0.5k | Статичный стиль кнопок (40×25, радиус 0, шрифт 12) и `menu_button` для пунктов меню. |
| `src/dialog.rs` | 210 | 1.7k | Модальные окна «Открыть/Сохранить проект»: путь, список `projects/*.nodera`, проверки. |
| `src/project.rs` | 235 | 1.9k | Формат проекта `nodera\|1`: запись и чтение графа в текстовый файл, без зависимостей. |
| `src/graph.rs` | 521 | 4.6k | Чистые данные графа: ноды, порты, связи, hit-testing, геометрия безье, восстановление из проекта. Luau и UI не знает. |
| `src/nodes.rs` | 179 | 1.4k | Реестр типов нод: `KindId`, спеки, upsert/удаление, синхронизация инстансов с типами. |
| `src/elements.rs` | 360 | 3.0k | Схема кастомных элементов ноды: разбор из Luau, цвета, высота в мировых единицах. Про egui не знает. |
| `src/luau.rs` | 1135 | 9.5k | Движок Luau: скан `nodes/`, hot reload, топологический пересчёт, песочница, бюджет, `fields`, логи консоли, файловый API, `ui`-элементы. |
| `src/canvas/mod.rs` | 602 | 5.2k | Сборка канваса: демо-граф, транспорт, поля ввода, сохранение/загрузка проекта, тесты кадра. |
| `src/canvas/state.rs` | 96 | 0.7k | Состояние UI: режим воспроизведения, зум, пан, drag, выделение, hover, меню, фильтр палитры. |
| `src/canvas/input.rs` | 272 | 2.3k | Интеракция: hover, drag нод, связи портов, удаление, ПКМ-меню, двойной клик → исходник ноды. |
| `src/canvas/draw.rs` | 298 | 2.6k | Отрисовка: сетка, оси, связи, ноды, текст с масштабом ноды, заголовок поверх тела, сообщения, readout. |
| `src/canvas/widgets.rs` | 240 | 2.1k | Раскладка и отрисовка тела ноды: `layout` даёт прямоугольники элементов, рисование и поле ввода пользуются одной раскладкой. |
| `src/canvas/textures.rs` | 144 | 1.3k | Кэш текстур: резолв пути, декод PNG/JPEG, лимиты, переиспользование по mtime. |
| `src/canvas/palette.rs` | 47 | 0.4k | UI палитры: фильтр и категории; используется ПКМ-меню и кнопкой `+ node`. |
| `src/canvas/transform.rs` | 32 | 0.3k | Мировые ↔ экранные координаты, ось Y вверх. |
| `nodes/README.md` | 131 | 2.6k | Контракт нод на Luau: поля, `fields`, типы элементов, файловый API, консоль. |
| `nodes/*.luau` | 9-38 | <0.1k | 13 скриптов-нод. |
| `nodes/assets/logo.png` | — | — | Демо-картинка 128×128 для `preview.luau`. |

Итого `src` ≈ 4.8k строк, ≈ 40k токенов.

## API по модулям (имя:строка)

### `src/main.rs`
`WINDOW_BG`:15, `NoderaApp`:17 (canvas, dialog, project, console), `new`:26, `file_menu`:36 (Открыть…/Сохранить/Сохранить как…/Выход), `view_menu`:77 (переключатель консоли), `save`:97 (путь проекта или диалог), `handle_dialog`:116 (итог `Dialog::show` → `load_project`/`save_project`), `console_window`:147 (окно логов + «Очистить»), `draw`:199 (каркас кадра), `logic`:226, `App::ui`:235, `clear_color`:239, `main`:244. Тесты: 260+ (`texts`:272, `run`:283).

### `src/ui.rs`
Константы:3-9, `button`:11 (своя отрисовка: `allocate_exact_size` + `rect_filled` + `galley`, hover/press-стилей нет), `menu_button`:31 (`MenuButton::from_button` со статичным триггером, содержимое меню в обычном стиле).

### `src/dialog.rs`
`PROJECT_DIR`:6, `Purpose` (`Open`/`Save`):9, `Outcome` (`Pending`/`Accepted`/`Cancelled`):14, `Dialog`:20 — `open`:29, `save`:33, `show`:47 (окно, поле пути, список файлов, подтверждение по Enter), `accept`:144 (расширение, проверка файла), `default_path`:162, `list_projects`:166. Тесты: 184+.

### `src/project.rs`
`EXTENSION`:8 (`nodera`), `HEADER`:9 (`nodera|1`), `SavedNode`:12, `SavedLink`:19, `Project`:27, `save`:32 (пропускает ноды с неизвестным типом и связи к ним), `load`:68 (строгий разбор, ошибки с номером строки), `parse`:118, `create_parent`:123. Тесты: 133+.

Формат: `nodera|1`, далее `node|<id>|<тип>|<x>|<y>` и `link|<from>|<index>|<to>|<index>` по строке.

### `src/graph.rs`
`NodeId`:4, `PortKind`:7, `PortRef`:13, `Link`:20, `Node`:25 — константы `WIDTH`/`HEADER_HEIGHT`/`PORT_ROW`/`FOOTER`:36-39, `body`:32 (высота тела с элементами, ставит канвас), `rows`:41, `height`:45, `bounds`:49, `port_count`:54, `port_label`:61, `port_position`:69 (`min_y + FOOTER + (rows-1-index) * PORT_ROW + PORT_ROW/2` — полоса портов над футером, индекс 0 наверху).
`PORT_RADIUS`:81, `Graph`:83 — `add_node`:104, `node`:128, `node_mut`:132, `restore_node`:136 (нода с сохранённым id из проекта), `bring_to_front`:159, `remove_node`:166, `connect`:171, `link`:189, `link_endpoints`:204, `node_at`:210, `port_at`:218, `link_at`:239.
Свободные: `link_points`:249, `bezier_point`:254, приватные `contains`:263, `distance`:267, `distance_to_segment`:271, `distance_to_link`:283. Тесты: 297+.

### `src/nodes.rs`
`KindId`:7, `NodeKind`:10 (+`matches`:20), `KindSpec`:26 (+`new`:35), `NodeRegistry`:46 — `empty`:58, `with_builtins`:65 (10 builtin-типов), `register`:80, `register_or_update`:96 (upsert по `name`), `remove_scripted`:108, `sync_instances`:115 (титул/порты инстансов + прунинг связей), `kind`:139, `id_of`:143, `grouped`:150, `matching`:160, `instantiate`:167.

### `src/elements.rs`
Константы `GAP`/`PAD`/`DEFAULT_TEXT_SIZE`/`DEFAULT_IMAGE_HEIGHT`/`DEFAULT_SPACER`/`BAR_HEIGHT`:3-8, `INPUT_HEIGHT`:9, `UNKNOWN_HEIGHT`:10, `LINE_SPACING`:12, `Element`:15 (`Text`/`Bar`/`Separator`/`Spacer`/`Image`/`Row`/`Column`/`TextInput`/`NumberInput`/`Unknown`), `Element::height`:53, `height`:68, `stack_height`:76, `list_from_lua`:81, `from_lua`:95, `from_table`:106 (разбор по `type`), `children`:156, `is_element`:165, `number`:169, `string`:177, `text_of`:181 (значение поля ввода строкой), `lua_text`:190, `parse_color`:201 (`#rgb`/`#rrggbb`), `digit`:223. Тесты: 226+.

### `src/luau.rs`
Константы:16-22 (`SCAN_INTERVAL`, `EVAL_INTERVAL`, `MESSAGE_TTL`, `MAX_LOGS`:500, `MAX_READ`:8 МБ), `Value`:25, `Stamp`:55, `Script`:70, `Message`:76, `Log`:82, `LuauEngine`:87 — `new`:105 (интеррупт, `install`, `sandbox`), `script_count`:150, `messages`:154, `notify`:160, `report`:164 (ошибки), `logs`:168 (снимок для консоли), `clear_logs`:176, `field`:180, `set_field`:184 (введённые пользователем значения), `lines`:192, `elements`:196, `reset`:200 (значения/элементы/`init`, поля ввода НЕ трогает), `scan`:209 (тик 250 мс), `evaluate`:268 (топопорядок, третий аргумент `fields`, `ui` после `evaluate`), `store`:306, `gather_inputs`:329, `call_node`:343, `inputs_table`:387, `fields_table`:410, `call_ui`:432 (ошибка → сообщение `ui: …`), `guarded`:461, `guarded_multi`:473 (бюджет 50 мс), `load_script`:485, `forget_missing`:522, `notice`/`fail`/`push`:531-557 (пишут и в `messages`, и в `logs`), `prune_messages`:559.
Свободные: `install`:564 (`print` → логи, таблица `nodera`), `value_text`:602, `resolve_path`:613 (только относительные пути, без `..`), `read_file`:635, `write_file`:653, `field`:671, `outputs_from`:677, `outputs_from_table`:691, `evaluation_order`:725, `script_files`:775, `file_stem`:790, `now_ms`:797. Тесты: 804+.

### `src/canvas/mod.rs`
`CVanvas`:17 (state/graph/registry/engine/textures), `new`:32 (builtins + `LuauEngine::new("nodes")` + `Textures::new("nodes")` + демо-граф Source → Add → Output, логика не считается), `ui`:61 (кадр: `scan`, `field_placements`, `sync_bodies`, отрисовка, поля ввода — пересчёта в кадре нет), `field_placements`:104 (прямоугольники `text_input`/`number_input`), `render_fields`:124 (`ui.put` с `TextEdit` поверх тела), `sync_bodies`:163, `play`:169 (один проход по всем нодам за клик), `pause`:175, `stop`:179, `save_project`:184, `load_project`:188 (пересборка графа, сообщения о пропущенных типах), `transport`:234, `controls`:254. Тесты: 297+ (`frame`:305).

### `src/canvas/state.rs`
`MIN_ZOOM`/`MAX_ZOOM`/`GRID_STEP_MM`:5-7, `Playback`:10 (`Stopped`/`Playing`/`Paused`, `is_playing`:18), `DragMode`:24, `CanvasState`:38, `zoom_on_position`:73, `zoom_in`/`zoom_out`:80/84, `center_view`:88, `world_tolerance`:93.

### `src/canvas/input.rs`
`handle_interaction`:8 (hover, скролл-зум, ЛКМ drag, Del/Backspace, курсор; `overlays`:15 — клики по полям ввода не двигают ноду), `source_path`:84 (путь к `.luau` ноды), `script_of`:93, `open_source`:97 (двойной клик → `cmd /c start`), `open_node_source`:104 (пункт меню «Open source»), `launch`:115, `node_menu`:122 (ПКМ: открыть исходник/удалить ноду, добавить, список нод), `begin_drag`:211, `finish_drag`:248, `apply_drag`:262, `update_cursor`:284.

### `src/canvas/draw.rs`
Цвета:11-20, `MIN_TEXT_PX`:21, `render_background`:23, `render_graph`:29, `render_readout`:73, `render_messages`:121, `draw_link`:142, `draw_node`:160 (тело → порты → заголовок последним, чтобы ничего не перекрыло название), `draw_grid`:246, `draw_axes`:282.

### `src/canvas/widgets.rs`
`Placement`:15 (элемент + прямоугольник), `layout`:20 (общая раскладка тела), `draw`:33, `body_area`:56 (между заголовком и полосой портов), `stack`:72 (столбец с `GAP`), `row`:103 (дети поровну по ширине), `draw_element`:134 (диспетчер по типу; поля ввода — подложка, текст рисует egui), `draw_image`:196, `placeholder`:227.

### `src/canvas/textures.rs`
`Entry`:11 (handle, размер, mtime), `Textures`:17 — `new`:23, `get`:30 (кэш по пути и mtime; провал запоминается), `resolve`:59 (`source` как есть, затем относительно `nodes/`), `load`:74 (лимиты 16 МБ и 4096 px, декод PNG/JPEG). Тесты: 97+.

### `src/canvas/palette.rs`
`render`:5 — фильтр по имени/категории, иначе меню по категориям; возвращает выбранный `KindId`.

### `src/canvas/transform.rs`
`CanvasTransform`:1, `new`:8 (offset = центр прямоугольника + пан), `to_screen`:19, `to_world`:26.

## Кадр

```
main::draw → панель меню File/View                               main.rs:199
             ├ File → диалог Открыть/Сохранить                   dialog.rs:47
             └ View → окно консоли (logs движка)                 main.rs:147
           → панель транспорта Play/Pause/Stop                   canvas/mod.rs:234
           → CVanvas::ui                                         canvas/mod.rs:61
             1. engine.scan(...)                                 luau.rs:209   (не чаще 250 мс, регистрация типов)
             2. field_placements + sync_bodies                   canvas/mod.rs:104/163
             3. draw::render_background                          draw.rs:23
             4. input::handle_interaction (overlays = поля)      input.rs:8
             5. draw::render_graph → widgets::draw               draw.rs:29 / widgets.rs:33
             6. draw::render_readout + messages                  draw.rs:73
             7. render_fields: TextEdit поверх тела нод          canvas/mod.rs:124
             8. controls (панель `+ node`, зум)                  canvas/mod.rs:254

Отдельно от кадра: клик `Play` → CVanvas::play:169 → engine.evaluate(..., force=true) → один проход
по графу (luau.rs:268, внутри тика — call_ui), затем sync_bodies. Пока кнопку не нажали, логика не идёт.
```

Владелец состояния — `NoderaApp` (диалог, путь проекта, консоль) и `CVanvas`: `CanvasState` (UI), `Graph` (данные), `NodeRegistry` (типы), `LuauEngine` (значения, элементы, `fields`, сообщения, логи), `Textures` (кэш картинок). `Graph` не знает про Luau; в отрисовку идут сообщения (`engine.messages`), элементы тела (`engine.elements`) и значения полей (`engine.field`).

## Контракт нод

`nodes/<имя>.luau` возвращает таблицу: `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`, `ui`. Подробности — `nodes/README.md`.

- `inputs` в `evaluate` и `ui` — таблица по именам портов, неподключённый вход = `nil`.
- `state` — значение из `init`, живёт до удаления ноды, переживает перезагрузку скрипта.
- `fields` — третий аргумент: введённые пользователем значения полей `text_input`/`number_input` (строки), переживают `Stop`.
- Возврат `evaluate` — таблица по именам выходов либо значения по порядку (`return a, b`).
- Возврат `ui` — список элементов тела: `text`, `bar`, `separator`, `spacer`, `image`, `row`, `column`, `text_input`, `number_input`; неизвестный `type` рисуется плейсхолдером.
- Нода без `evaluate` — транзит: вход `i` → выход `i`; `ui` работает и без `evaluate`.
- Ошибка скрипта не ломает ноду: остаётся последняя рабочая версия, текст ошибки — в левом нижнем углу канваса.
- `print(...)` из скрипта попадает в **View → Console**; там же сообщения движка.

### Файловый API (в песочнице, вместо `io`)

- `nodera.read_file(path)` → `text, err`
- `nodera.write_file(path, text)` → `ok, err`
- `nodera.file_exists(path)` → `bool`
- Путь относительный, без `..`; чтение ограничено 8 МБ (`luau.rs:613`).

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

## Инварианты

- `Play` прогоняет граф ровно один раз за клик (`canvas/mod.rs:169`); в кадре логика не исполняется, `Pause` оставляет значения, `Stop` очищает значения и состояние `init` (`luau.rs:200`).
- `Playback` хранится только ради подсветки кнопок; автореплея и таймеров нет, кадр идёт по событиям окна.
- Порты лежат в полосе `[min_y + FOOTER, min_y + FOOTER + rows*PORT_ROW]`, индекс 0 — верхний ряд (`graph.rs:69`); заголовок рисуется последним (`draw.rs:160`), поэтому название ноды ничем не перекрывается. Это закреплено тестами `graph.rs:470` и `canvas/mod.rs:484`.
- Кнопки без hover/press-состояний: `ui.rs:11` рисует кнопку сам, `ui.rs:31` делает то же для триггера меню.
- `evaluate` исполняется в UI-потоке, бюджет 50 мс на вызов (`luau.rs:19`, `guarded`:461).
- Результаты (`engine.lines`) в ноде не рисуются, хранятся для будущего вывода.
- Высота тела ноды = `elements::height` её элементов, пересчитывается каждый кадр в `sync_bodies` (`canvas/mod.rs:163`), поэтому `bounds`, `port_position` и hit-testing учитывают элементы автоматически.
- `ui` вызывается в том же тике после `evaluate` (`luau.rs:268`); во время отрисовки Lua не исполняется — канвас рисует готовый список.
- Поля ввода рисуются egui поверх тела (`canvas/mod.rs:124`), их прямоугольники те же, что и у элементов (`widgets.rs:20`); клик по полю не двигает ноду (`input.rs:61`).
- Элементы живут только при `Playing`/`Paused`: `Stop` вызывает `engine.reset`, и тело схлопывается. `fields` при `Stop` сохраняются.
- Размеры элементов — в мировых единицах (как ширина ноды 170), масштабируются вместе с нодой; отрисовка обрезана прямоугольником ноды (`widgets.rs:45`).
- Картинка декодируется один раз и кэшируется по пути и mtime; лимиты 16 МБ и 4096 px, провал не повторяется до изменения файла (`textures.rs:30`).
- Неизвестный `type` элемента не ломает ноду: рисуется серый плейсхолдер (`widgets.rs:134`).
- Текст ноды масштабируется вместе с нодой (13 px заголовок, 11 px порты, умножаются на зум); при размере шрифта меньше `MIN_TEXT_PX` (6 px) внутри ноды не рисуется ничего (`draw.rs:21`).
- Скан скриптов — 250 мс, TTL сообщения — 10 с, максимум 4 сообщения, лог консоли — до 500 строк.
- Песочница Luau включена (`luau.rs:144`); доступны `print`, `math`, `string`, `table`, `typeof` и безопасный набор, плюс таблица `nodera` (файлы).
- Проект — текстовый файл `projects/*.nodera` с заголовком `nodera|1`; тип берётся по имени, неизвестный тип пропускается с сообщением (`canvas/mod.rs:188`).
- Горячая перезагрузка: тип обновляется по `name`, инстансы сохраняют id, порты синхронизируются, связи с исчезнувшими портами удаляются (`nodes.rs:115`).
- Связь допустима только выход → вход, не сам с собой; на входе остаётся последняя связь (`graph.rs:171`).

## Индекс задач

- Добавить тип ноды на Rust → `nodes.rs:65`; на Luau → новый файл в `nodes/` + `nodes/README.md`.
- Порты, размеры и hit-testing ноды → `graph.rs:25`/`81`/`218`/`239`.
- Связи и их геометрия → `graph.rs:171`/`204`/`249`.
- ПКМ-меню и палитра → `input.rs:122`, `palette.rs:5`.
- Двойной клик → исходник ноды → `input.rs:84`/`97`/`104`.
- Отрисовка ноды → `draw.rs:160`.
- Пересчёт, порядок, ошибки Luau → `luau.rs:268`/`725`/`485`.
- Поля ввода: схема → `elements.rs:15`, раскладка → `widgets.rs:20`, отрисовка → `canvas/mod.rs:124`, значения → `luau.rs:180`/`410`.
- Консоль: логи → `luau.rs:168`/`564`, окно → `main.rs:147`.
- Сохранение проекта: формат → `project.rs:32`/`68`, диалог → `dialog.rs:47`, применение → `canvas/mod.rs:188`, меню → `main.rs:36`.
- Зум, пан, координаты → `state.rs:73`, `transform.rs:19`/`26`.
- Демо-граф и панель управления → `canvas/mod.rs:32`/`254`.
- Воспроизведение логики (Play/Pause/Stop) → `canvas/mod.rs:169-234`, `state.rs:10`.
- Верхняя панель `File`/`View` → `main.rs:36`/`77`.
- Стиль кнопок → `ui.rs:11`/`ui.rs:31` (40×25, радиус 0, шрифт 12, без hover/press).
- Текст нод и его масштаб → `draw.rs:160` (шрифт × зум, скрытие при < 6 px).
- Высота ноды и позиции портов → `graph.rs:45`/`69`, тело ноды → `graph.rs:32`, `canvas/mod.rs:163`.
- Кастомные элементы ноды: схема и высота → `elements.rs:15`/`68`, раскладка → `widgets.rs:20`, пример → `nodes/preview.luau`.
- Картинки: кэш и резолв пути → `textures.rs:30`/`59`, лимиты и декод → `textures.rs:74`.
- Хук `ui` в движке → `luau.rs:432`/`485`, вызов в тике → `luau.rs:268`.
