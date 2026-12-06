return {
    name = "Search Files",
    category = "File",
    inputs = { { "root", "string" } },
    outputs = { { "paths", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local root = inputs.root or fields.root or ""
        local pattern = fields.pattern or ""

        if root == "" then
            return { paths = {}, count = 0, ok = false }
        end

        local found, err = nodera.search(root, pattern)

        if found == nil then
            print(string.format("search %s: %s", root, tostring(err)))
            return { paths = {}, count = 0, ok = false }
        end

        return { paths = found, count = #found, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "root", size = 10, color = "#96969a" },
            { type = "file_input", key = "root", mode = "open", value = fields.root or "" },
            { type = "text", value = "pattern", size = 10, color = "#96969a" },
            { type = "text_input", key = "pattern", value = fields.pattern or "" },
        }
    end,
}