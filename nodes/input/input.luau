return {
    name = "Input",
    category = "Input",
    inputs = {},
    outputs = { { "value", "string" } },
    evaluate = function(inputs, state, fields)
        return { value = fields.text or "" }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "Value", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
        }
    end,
}
