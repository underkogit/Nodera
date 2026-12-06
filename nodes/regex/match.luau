return {
    name = "Regex Match",
    category = "Regex",
    inputs = { { "text", "string" }, { "pattern", "string" } },
    outputs = { { "match", "string" }, { "start", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = inputs.text or fields.text or ""
        local pattern = inputs.pattern or fields.pattern or ""

        if text == "" or pattern == "" then
            return { match = "", start = 0, ok = false }
        end

        local found, err = nodera.regex_match(pattern, text)

        if found == nil then
            print(string.format("regex %s: %s", pattern, tostring(err)))
            return { match = "", start = 0, ok = false }
        end

        if found.match == nil then
            return { match = "", start = 0, ok = false }
        end

        return { match = found.match, start = found.start, ok = true }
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