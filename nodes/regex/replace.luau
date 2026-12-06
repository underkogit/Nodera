return {
    name = "Regex Replace",
    category = "Regex",
    inputs = { { "text", "string" } },
    outputs = { { "text", "string" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = inputs.text or fields.text or ""
        local pattern = fields.pattern or ""
        local replacement = fields.replacement or ""

        if text == "" or pattern == "" then
            return { text = text, count = 0, ok = false }
        end

        local result, count, err = nodera.regex_replace(pattern, text, replacement)

        if result == nil then
            print(string.format("regex %s: %s", pattern, tostring(err)))
            return { text = text, count = 0, ok = false }
        end

        return { text = result, count = count, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "pattern", size = 10, color = "#96969a" },
            { type = "text_input", key = "pattern", value = fields.pattern or "" },
            { type = "text", value = "replacement", size = 10, color = "#96969a" },
            { type = "text_input", key = "replacement", value = fields.replacement or "" },
        }
    end,
}