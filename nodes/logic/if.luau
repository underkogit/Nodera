return {
    name = "If",
    category = "Logic",
    container = true,
    help = "Condition area. Nodes dropped inside run only while cond is true. The out value is yes when cond is true, otherwise no.",
    inputs = { { "cond", "bool" }, { "yes", "any" }, { "no", "any" } },
    outputs = { { "out", "any" } },
    evaluate = function(inputs)
        if inputs.cond == true then
            return { out = inputs.yes }
        end

        return { out = inputs.no }
    end,
}
