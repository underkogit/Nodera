return {
    name = "Group Output",
    category = "Group",
    help = "One parameter a grouped node returns. Set the name and the type, then group the selection: every Group Output becomes an output port of the new node.",
    inputs = { { "value", "any" } },
    outputs = {},
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "returns", size = 10, color = "#96969a" },
            { type = "text_input", key = "name", value = fields.name or "out" },
            { type = "select", key = "type", value = fields.type or "any", options = { "any", "number", "string", "bool", "bytes" } },
        }
    end,
}
