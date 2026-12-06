return {
    name = "Read Bytes",
    category = "Bytes",
    inputs = {},
    outputs = { { "bytes", "bytes" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local path = fields.path or ""

        if path == "" then
            return { bytes = nil, ok = false }
        end

        local bytes, err = nodera.read_bytes(path)

        if bytes == nil then
            print(string.format("read %s: %s", path, tostring(err)))
            return { bytes = nil, ok = false }
        end

        return { bytes = bytes, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "path", size = 10, color = "#96969a" },
            { type = "file_input", key = "path", mode = "open", value = fields.path or "" },
        }
    end,
}
