return {
    name = "And",
    category = "Logic",
    help = "True only when both inputs are true.",
    inputs = { { "a", "bool" }, { "b", "bool" } },
    outputs = { { "result", "bool" } },
    evaluate = function(inputs)
        return { result = inputs.a == true and inputs.b == true }
    end,
}
