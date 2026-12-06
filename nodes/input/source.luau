return {
    name = "Source",
    category = "Input",
    inputs = {},
    outputs = { { "value", "number" }, { "value2", "number" }, { "value2", "number" } },
    evaluate = function()
        return { value = 1 , value2 = 10 }
    end,
}
