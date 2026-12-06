return {
    name = "Write File",
    category = "File",
    inputs = { { "path", "string" }, { "text", "string" } },
    outputs = { { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local path = inputs.path or fields.path or ""
        local text = inputs.text or fields.text or ""

        if path == "" then
            return { ok = false }
        end

        local ok, err = nodera.write_file(path, tostring(text))

        if ok == nil then
            print(string.format("write %s: %s", path, tostring(err)))
            return { ok = false }
        end

        return { ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "path", size = 10, color = "#96969a" },
            { type = "file_input", key = "path", mode = "save", value = fields.path or "" },
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
        }
    end,
}
