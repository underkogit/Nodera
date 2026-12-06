return {
    name = "Sine",
    category = "Math",
    inputs = { { "degrees", "number" } },
    outputs = { { "value", "number" } },
    evaluate = function(inputs)
        return { value = math.sin(math.rad(inputs.degrees or 0)) }
    end,
}
