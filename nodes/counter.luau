return {
    name = "Counter",
    category = "Utility",
    inputs = { "step" },
    outputs = { "count" },
    init = function()
        return { count = 0 }
    end,
    evaluate = function(inputs, state)
        state.count += inputs.step or 1
        return { count = state.count }
    end,
}
