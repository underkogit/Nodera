return {
    name = "Sine",
    category = "Math",
    inputs = { "degrees" },
    outputs = { "value" },
    evaluate = function(inputs)
        return { value = math.sin(math.rad(inputs.degrees or 0)) }
    end,
}
