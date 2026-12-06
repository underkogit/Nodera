return {
    name = "Not",
    category = "Logic",
    help = "Inverts the value: true becomes false.",
    inputs = { { "value", "bool" } },
    outputs = { { "result", "bool" } },
    evaluate = function(inputs)
        return { result = inputs.value ~= true }
    end,
}
