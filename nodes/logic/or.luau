return {
    name = "Or",
    category = "Logic",
    help = "True when at least one input is true.",
    inputs = { { "a", "bool" }, { "b", "bool" } },
    outputs = { { "result", "bool" } },
    evaluate = function(inputs)
        return { result = inputs.a == true or inputs.b == true }
    end,
}
