local CHOICES = { "yes", "no" }

local pick = function(value, fallback)
    if value == "yes" or value == "no" then
        return value
    end

    return fallback
end

return {
    name = "Read Lines",
    category = "File",
    inputs = { { "path", "string" } },
    outputs = { { "lines", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local path = inputs.path or fields.path or ""

        if path == "" then
            return { lines = {}, count = 0, ok = false }
        end

        local lines, err = nodera.read_lines(path, {
            trim = pick(fields.trim, "no") == "yes",
            skip_empty = pick(fields.skip_empty, "no") == "yes",
        })

        if lines == nil then
            print(string.format("read %s: %s", path, tostring(err)))
            return { lines = {}, count = 0, ok = false }
        end

        local limit = math.floor(tonumber(fields.limit or "0") or 0)

        if limit > 0 then
            lines = nodera.list.take(lines, limit)
        end

        return { lines = lines, count = #lines, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "path", size = 10, color = "#96969a" },
            { type = "file_input", key = "path", mode = "open", value = fields.path or "" },
            { type = "row", children = {
                { type = "text", value = "limit", size = 10, color = "#96969a" },
                { type = "text", value = "trim", size = 10, color = "#96969a" },
            } },
            { type = "row", children = {
                { type = "number_input", key = "limit", value = fields.limit or "0" },
                { type = "select", key = "trim", value = pick(fields.trim, "no"), options = CHOICES },
            } },
            { type = "text", value = "skip empty", size = 10, color = "#96969a" },
            { type = "select", key = "skip_empty", value = pick(fields.skip_empty, "no"), options = CHOICES },
        }
    end,
}
