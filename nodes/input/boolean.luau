return {
    name = "Boolean",
    category = "Input",
    help = "Toggle between true and false.",
    inputs = {},
    outputs = { { "value", "bool" } },
    evaluate = function(inputs, state, fields)
        return { value = fields.value == "true" }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "value", size = 10, color = "#96969a" },
            { type = "toggle", key = "value", value = fields.value == "true" },
        }
    end,
}
