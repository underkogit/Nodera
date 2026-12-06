return {
    name = "Text Input",
    category = "Input",
    inputs = {},
    outputs = { { "text", "string" } },
    evaluate = function(inputs, state, fields)
        return { text = fields.text or "hello" }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "hello" },
        }
    end,
}
