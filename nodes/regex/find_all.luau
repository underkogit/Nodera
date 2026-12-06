return {
    name = "Regex Find All",
    category = "Regex",
    inputs = { { "text", "string" }, { "pattern", "string" } },
    outputs = { { "matches", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = inputs.text or fields.text or ""
        local pattern = inputs.pattern or fields.pattern or ""

        if text == "" or pattern == "" then
            return { matches = {}, count = 0, ok = false }
        end

        local found, err = nodera.regex_find_all(pattern, text)

        if found == nil then
            print(string.format("regex %s: %s", pattern, tostring(err)))
            return { matches = {}, count = 0, ok = false }
        end

        return { matches = found, count = #found, ok = true }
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