return {
    name = "Text Find",
    category = "Text",
    inputs = { { "text", "string" } },
    outputs = { { "index", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { index = -1, ok = false }
        end

        local needle = fields.needle or ""

        if needle == "" then
            return { index = -1, ok = false }
        end

        local at = string.find(tostring(source), needle, 1, true)

        if at == nil then
            return { index = -1, ok = true }
        end

        return { index = at - 1, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "needle", size = 10, color = "#96969a" },
            { type = "text_input", key = "needle", value = fields.needle or "" },
        }
    end,
}
