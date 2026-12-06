return {
    name = "List Dir",
    category = "File",
    inputs = { { "path", "string" } },
    outputs = { { "entries", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local path = inputs.path or fields.path or ""

        if path == "" then
            return { entries = {}, count = 0, ok = false }
        end

        local names, err = nodera.list_dir(path)

        if names == nil then
            print(string.format("list %s: %s", path, tostring(err)))
            return { entries = {}, count = 0, ok = false }
        end

        return { entries = names, count = #names, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "path", size = 10, color = "#96969a" },
            { type = "file_input", key = "path", mode = "open", value = fields.path or "" },
        }
    end,
}