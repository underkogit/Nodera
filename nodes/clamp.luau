return {
    name = "Clamp",
    category = "Math",
    inputs = { "value", "low", "high" },
    outputs = { "result" },
    evaluate = function(inputs)
        return { result = math.clamp(inputs.value or 0, inputs.low or 0, inputs.high or 1) }
    end,
}
