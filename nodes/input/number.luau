return {
    name = "Number",
    category = "Input",
    inputs = {},
    outputs = { { "value", "number" }, { "text", "string" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = fields.value or ""
        local number = tonumber(text)

        if number == nil or number ~= number then
            return { value = 0, text = text, ok = false }
        end

        return { value = number, text = tostring(number), ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "value", size = 10, color = "#96969a" },
            { type = "number_input", key = "value", value = fields.value or "" },
        }
    end,
}
