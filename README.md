# Nodera

A node-graph editor written in Rust (egui/eframe). Nodes are written in Luau: each `nodes/<category>/<name>.luau` file returns a table containing ports and logic, and the editor picks it up without restarting. Values carried by connections are dynamic: `nil`, booleans, numbers, text, and byte arrays. Nodes can read and write files, decode bytes to text, slice them by offset, and display images.

The project is a single binary with no network access or external runtime. Node logic runs in a Luau sandbox; the editor itself remains in Rust.

## Features

- Canvas: pan, zoom from 0.05 to 16, grid, eight resize handles, selection box, multi-node movement, and snapping positions and sizes to the grid.
- Evaluation: `Play` evaluates the graph in topological order, processing nodes in 12 ms batches so the window stays responsive. `Stop` clears the remaining queue without changing values that have already been computed.
- Timings: each node’s time is shown in its header, and the total evaluation time appears in the bottom panel.
- 128-step history. All project-changing actions can be undone: moving or resizing, adding or deleting nodes, connections, field input, and loading a file.
- Hot script reload: scans every 250 ms for changes in modification time and file size. A script with an error does not break its node—the last working version is retained, and the error is shown on the canvas.
- Node bodies are built from elements: text, indicators, separators, spacers, images, input fields, file pickers, and combo boxes.
- Files and bytes: read and write text, read bytes, slice, join, XOR, search, and checksum byte arrays, decode using eight encodings, and display images from memory.
- Text: join, slice by UTF-8 characters, change case, replace, search, measure length, and parse numbers.
- Projects use the `*.nodera` text format; field values are saved along with the graph.
- Console: `print` output from scripts and engine messages.

## Build and run

Requirements: Windows x64, stable Rust, and Cargo. The toolchain is pinned in `rust-toolchain.toml` (`stable-x86_64-pc-windows-msvc`). Dependencies are already in Cargo’s local cache, so the build works offline.

```powershell
cargo build --release
cargo run
```

The release build uses `lto`, `strip`, and `codegen-units = 1`. You can move the build directory outside the repository: `$env:CARGO_TARGET_DIR='.build'` (`.build` and `target` are already in `.gitignore`). The window is 1280×800, with a minimum size of 800×600.

Run all commands from the repository root: node scripts are searched for in the `nodes` directory relative to the current working directory. When launched from another directory, only built-in types are available.

A demo graph, `Source → Add → Output`, is on the canvas at startup. Click `Play` in the bottom panel.

## Controls

| Action | How |
| --- | --- |
| Move a node | Left-click and drag; if the node is already selected, the whole selection moves |
| Add a node to the selection | Shift + left-click |
| Create a connection | Drag from one port to another |
| Delete a connection | Left-click the connection |
| Select with a marquee | Left-click and drag over empty space; Shift adds to the current selection |
| Resize a node | Drag any of the eight handles |
| Pan | Middle-click and drag |
| Zoom | Mouse wheel (toward the cursor), `−` and `+` buttons (around the center), `⊡` resets the view |
| Menus and palette | Right-click empty space; right-click a node for its menu |
| Open node source | Double-click the node or right-click → `Open source` |
| Delete selection | `Delete` or `Backspace` |
| Copy / cut / paste | `Ctrl+C` / `Ctrl+X` / `Ctrl+V` |
| Select everything | `Ctrl+A` |
| Open project | `Ctrl+O` |
| Close project | `Ctrl+W` |
| Save / Save as | `Ctrl+S` / `Ctrl+Shift+S` |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` or `Ctrl+Shift+Z` |

The `File` menu duplicates these actions. `View` opens the console and provides two independent grid-snapping options: one for position and one for size.

Copy, cut, and paste use an in-program clipboard only: nothing is read from or written to the OS clipboard. A copied selection keeps its links, node sizes, and typed field values, so a pasted group is wired exactly like the original. Nodes land under the mouse pointer (or at the view center when the pointer is off-canvas), and every following paste is offset a little so the copies do not sit on top of each other.

Every node carries a `?` button in the top-right corner of its header; hovering it shows the hint declared by the node script's `help` field, or `привет` for scripts that declare none.

Closing a project clears the graph, history, values, fields, timings, logs, and image cache. Grid checkboxes and view settings persist after closing.

## Nodes

Node types are defined by scripts in `nodes/`, grouped into category subfolders (`input`, `math`, `utility`, `output`, `file`, `bytes`, `text`); the scan is recursive, and the folders `bytes` and `text` match the palette category set by the script's `category` field. Ready-made types:

| Script | Type | Category | Inputs | Outputs |
| --- | --- | --- | --- | --- |
| `input/source.luau` | Source | Input | — | value, value2 |
| `input/text_input.luau` | Text Input | Input | — | text |
| `input/number.luau` | Number | Input | — | value, text, ok |
| `input/numbers.luau` | Numbers | Input | — | text, count, bytes, ok |
| `math/add.luau` | Add | Math | a, b | result |
| `math/multiply.luau` | Multiply | Math | a, b | result |
| `math/clamp.luau` | Clamp | Math | value, low, high | result |
| `math/sine.luau` | Sine | Math | degrees | value |
| `utility/counter.luau` | Counter | Utility | step | count |
| `output/output.luau` | Output | Output | value | — |
| `output/preview.luau` | Preview | Output | value | — |
| `output/print.luau` | Print | Output | value | — |
| `output/view_image.luau` | View Image | Output | bytes | — |
| `file/file_read.luau` | Read File | File | path | text, ok |
| `file/file_write.luau` | Write File | File | path, text | ok |
| `bytes/read_bytes.luau` | Read Bytes | Bytes | — | bytes, ok |
| `bytes/byte_range.luau` | Byte Range | Bytes | bytes | slice, count, ok |
| `bytes/bytes_to_text.luau` | Bytes to Text | Bytes | bytes | text, ok |
| `bytes/from_text.luau` | Text to Bytes | Bytes | text | bytes, count, ok |
| `bytes/join.luau` | Join Bytes | Bytes | a, b | bytes, count, ok |
| `bytes/xor.luau` | XOR Bytes | Bytes | bytes, key | bytes, count, ok |
| `bytes/find.luau` | Find Bytes | Bytes | bytes, pattern | index, ok |
| `bytes/checksum.luau` | Checksum | Bytes | bytes | sum, count, ok |
| `text/join.luau` | Text Join | Text | a, b | text, ok |
| `text/slice.luau` | Text Slice | Text | text | text, count, ok |
| `text/case.luau` | Text Case | Text | text | text, ok |
| `text/replace.luau` | Text Replace | Text | text | text, ok |
| `text/find.luau` | Text Find | Text | text | index, ok |
| `text/length.luau` | Text Length | Text | text | chars, bytes, ok |
| `text/number.luau` | Text to Number | Text | text | number, ok |

A script with the same `name` as a built-in type replaces it. Without scripts, these types are available: `Source`, `Number`, `String`, `Add`, `Subtract`, `Multiply`, `Divide`, `Clamp`, `Output`, and `Print`. The shipped `nodes/` take over most of them, so only `String`, `Subtract`, and `Divide` stay script-less. A node without `evaluate` acts as a pass-through.

Ports may also declare a data type: `inputs = { { "a", "number" }, { "b", "string" }, "flag" }` or `{ name = "a", type = "number" }`. The type is printed next to the port name on the canvas (`a (number)`) and is a label only — values carried by links stay dynamic.

### Custom nodes

Example: `nodes/math/half.luau`:

```lua
return {
    name = "Half",
    category = "Math",
    inputs = { "value" },
    outputs = { "result" },
    evaluate = function(inputs, state, fields)
        return { result = (inputs.value or 0) / 2 }
    end,
}
```

Save the file and the type will appear in the palette after about 250 ms. Existing nodes retain their IDs; ports are synchronized, and connections to removed ports are deleted.

The full contract is documented in [nodes/README.md](nodes/README.md): fields `name`, `category`, `inputs`, `outputs`, `init`, `evaluate`, and `ui`; body elements; hot reload; and sandbox restrictions.

### Node body

`ui(inputs, state, fields)` returns a list of elements. Types: `text`, `bar`, `separator`, `spacer`, `image`, `row`, `column`, `text_input`, `number_input`, `file_input`, and `select`. An element with a `key` becomes an input field: its value is stored in `fields[key]` and saved with the project.

Example with a field and combo box:

```lua
ui = function(inputs, state, fields)
    return {
        { type = "text", value = "format" },
        { type = "select", key = "format", options = { "UTF-8", "CP866" }, value = "UTF-8" },
    }
end,
```

The node height grows to fit its elements. Elements scale with the canvas; text stays at physical-pixel size and does not become blurry.

### Files and bytes

The sandbox has no `io` library; use the `nodera` table instead:

| Call | Returns |
| --- | --- |
| `nodera.read_file(path)` | `text, err` |
| `nodera.read_bytes(path)` | `bytes, err` |
| `nodera.write_file(path, text)` | `ok, err` |
| `nodera.file_exists(path)` | `bool` |
| `nodera.bytes(values)` | `bytes, err` |
| `nodera.decode(bytes, format)` | `text, err` |

Paths may be absolute or relative; relative paths are resolved from the launch directory, and `..` is allowed. Reads are limited to 8 MB; writing creates parent directories.

Bytes are a distinct value type: `#data` gives the length, `data[i]` gives a number from 0 to 255, and `tostring` gives the size. To pass bytes from `evaluate`, use only `nodera.bytes(...)`; a plain table is sent over the connection as the text `<table>`.

An image can be specified by path or byte array. PNG and JPEG files are decoded on a background `rayon` thread; the cache uses the file modification time or a content fingerprint. Limits: 16 MB and 4096 px per side.

## Projects

A project is a text file with a header and line-based records:

```
nodera|1
node|1|Source|-260|40|170|80
field|9|offset|1
link|1|0|3|0
```

- `node|id|kind|x|y|w|h` — node and its size. Older lines without `w` and `h` are read using the default size.
- `field|id|key|value` — input-field value. The characters `|`, `\`, and line breaks are escaped.
- `link|from|from_index|to|to_index` — connection from an output to an input.

Unknown node types are skipped when loading, with a message; the rest of the graph is opened. Demo projects are in `projects/`: `project.nodera` and `live.nodera`.

## Code layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Entry point, window, `rust-i18n` integration |
| `src/app.rs` | Window state, menus, keyboard shortcuts, opening and saving projects |
| `src/graph.rs` | Graph data: nodes, ports, connections, resize handles, geometry, hit testing |
| `src/nodes.rs` | Node-type registry and built-in types |
| `src/elements.rs` | Schema for node-body elements |
| `src/project.rs` | `*.nodera` format and escaping |
| `src/history.rs` | Undo snapshot stack |
| `src/luau.rs`, `src/luau/` | Luau engine: scanning, sandbox, budget, values, bytes, codecs, file API |
| `src/canvas/` | Canvas: input, rendering, text, textures, palette, theme |
| `src/ui/` | Panels, menus, console, native dialogs, UI font |
| `nodes/` | Node scripts in category subfolders and demo images |
| `projects/` | Example projects |
| `locales/en.yml` | UI strings |

State ownership: `NoderaApp` holds the project path and console flag; `CVanvas` holds canvas state, graph, node-type registry, Luau engine, texture cache, and history. `Graph` knows nothing about Luau or egui; rendering receives ready-made body elements, timing values, and messages.

Frame flow: scan scripts → evaluation step or idle body update → input fields → rendering → readout and messages → `+ node` panel and zoom.

## Tests

```powershell
cargo test --offline
```

There are 151 tests and 3 benchmarks marked `#[ignore]`: `canvas::transform::zoom_text_cost`, `canvas::tests::zoom_frame_cost`, and `canvas::textures::bytes_memo_cost`.

```powershell
cargo test --offline -- zoom_frame_cost --ignored --nocapture
```

Performance reference: a frame with 43 nodes during continuous zoom averages about 9 ms, with a worst frame of up to 32 ms (debug build, cold glyph atlas). Glyphs are rasterized with a per-frame budget; textures are decoded outside the UI thread.

## Limitations

- The build is configured for Windows: system UI font, native `rfd` dialogs, and opening source files via `cmd /c start`.
- The interface is English-only; all strings come from `locales/en.yml`.
- `evaluate` runs on the UI thread with a 50 ms budget per call. Blocking I/O in a node will slow down the frame.
- Connection types are not checked: values are converted in Luau on the node side (`tonumber`, `tostring`).
- Evaluation results are stored in the engine but are not drawn in node bodies—they are shown by `Output`, `Preview`, `Print`, and `ui`.
- Connections are allowed only from an output to an input, and not to the same node; only the last connection to an input is retained.

## Documentation

- [PROJECT_MAP.md](PROJECT_MAP.md) — file map, API by line, invariants, and task index.
- [nodes/README.md](nodes/README.md) — full Luau node contract.
- [REFACTOR_REPORT.md](REFACTOR_REPORT.md) — historical report on code changes.