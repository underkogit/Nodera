return {
    name = "Multiply",
    category = "Math",
    inputs = { { "a", "number" }, { "b", "number" } },
    outputs = { { "result", "number" } },
    evaluate = function(inputs)
        return { result = (inputs.a or 0) * (inputs.b or 0) }
    end,
}
