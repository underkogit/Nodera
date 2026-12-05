return {
    name = "Multiply",
    category = "Math",
    inputs = { "a", "b" },
    outputs = { "result" },
    evaluate = function(inputs)
        return { result = (inputs.a or 0) * (inputs.b or 0) }
    end,
}
