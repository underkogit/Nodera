return {
    name = "Read File",
    category = "File",
    inputs = { "path" },
    outputs = { "text", "ok" },
    evaluate = function(inputs, state, fields)
        local path = inputs.path or fields.path or ""

        if path == "" then
            return { text = "", ok = false }
        end

        local text, err = nodera.read_file(path)

        if text == nil then
            print(string.format("read %s: %s", path, tostring(err)))
            return { text = "", ok = false }
        end

        return { text = text, ok = true }
    end,
    ui = function(inputs, state, fields)
        local list = {}

        if inputs.path == nil then
            table.insert(list, { type = "text", value = "path", size = 10, color = "#96969a" })
            table.insert(list, { type = "text_input", key = "path", value = fields.path or "" })
        end

        return list
    end,
}
