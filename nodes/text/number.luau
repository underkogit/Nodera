return {
    name = "Text to Number",
    category = "Text",
    inputs = { { "text", "string" } },
    outputs = { { "number", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { number = 0, ok = false }
        end

        local value = tonumber(source)

        if value == nil then
            return { number = 0, ok = false }
        end

        return { number = value, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
        }
    end,
}
