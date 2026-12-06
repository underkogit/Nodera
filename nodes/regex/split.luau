return {
    name = "Regex Split",
    category = "Regex",
    inputs = { { "text", "string" } },
    outputs = { { "parts", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = inputs.text or fields.text or ""
        local pattern = fields.pattern or ""

        if text == "" or pattern == "" then
            return { parts = {}, count = 0, ok = false }
        end

        local parts, err = nodera.regex_split(pattern, text)

        if parts == nil then
            print(string.format("regex %s: %s", pattern, tostring(err)))
            return { parts = {}, count = 0, ok = false }
        end

        return { parts = parts, count = #parts, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "pattern", size = 10, color = "#96969a" },
            { type = "text_input", key = "pattern", value = fields.pattern or "" },
        }
    end,
}