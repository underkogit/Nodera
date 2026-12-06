return {
    name = "Delete File",
    category = "File",
    inputs = { { "path", "string" } },
    outputs = { { "ok", "bool" }, { "error", "string" } },
    evaluate = function(inputs, state, fields)
        local path = inputs.path or fields.path or ""

        if path == "" then
            return { ok = false, error = "empty path" }
        end

        local removed, err = nodera.remove_file(path)

        if removed == nil then
            print(string.format("delete %s: %s", path, tostring(err)))
            return { ok = false, error = tostring(err) }
        end

        return { ok = true, error = "" }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "path", size = 10, color = "#96969a" },
            { type = "text_input", key = "path", value = fields.path or "" },
        }
    end,
}