return {
    name = "Number Input",
    category = "Input",
    inputs = {},
    outputs = { "value" },
    evaluate = function(inputs, state, fields)
        return { value = tonumber(fields.value) or 0 }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "value", size = 10, color = "#96969a" },
            { type = "number_input", key = "value", value = fields.value or "0" },
        }
    end,
}
