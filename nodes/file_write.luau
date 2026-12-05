return {
    name = "Write File",
    category = "File",
    inputs = { "path", "text" },
    outputs = { "ok" },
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
        local list = {}

        if inputs.path == nil then
            table.insert(list, { type = "text", value = "path", size = 10, color = "#96969a" })
            table.insert(list, { type = "text_input", key = "path", value = fields.path or "" })
        end

        if inputs.text == nil then
            table.insert(list, { type = "text", value = "text", size = 10, color = "#96969a" })
            table.insert(list, { type = "text_input", key = "text", value = fields.text or "" })
        end

        return list
    end,
}
