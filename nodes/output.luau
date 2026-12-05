return {
    name = "Output",
    category = "Output",
    inputs = { "value" },
    outputs = {},
    ui = function(inputs)
        return {
            { type = "text", value = "value: " .. tostring(inputs.value) },
        }
    end,
}
