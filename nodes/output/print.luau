return {
    name = "Print",
    category = "Output",
    inputs = { { "value", "any" } },
    outputs = {},
    init = function()
        return { previous = nil }
    end,
    evaluate = function(inputs, state)
        if inputs.value ~= state.previous then
            print(string.format("print: %s", tostring(inputs.value)))
            state.previous = inputs.value
        end
    end,
}
