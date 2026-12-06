return {
    name = "Counter_unlimited",
    category = "Utility",
    inputs = { { "step", "number" } },
    outputs = { { "count", "number" } },
    init = function()
        return { count = 0 }
    end,
    evaluate = function(inputs, state)
       
        state.count += inputs.step or 1

        
        return { count = state.count }
    end,
}
