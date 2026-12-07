return {
    name = "Group Input",
    category = "Group",
    help = "One parameter a grouped node accepts. Set the name and the type, then group the selection: every Group Input becomes an input port of the new node.",
    inputs = {},
    outputs = { { "value", "any" } },
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "accepts", size = 10, color = "#96969a" },
            { type = "text_input", key = "name", value = fields.name or "in" },
            { type = "select", key = "type", value = fields.type or "any", options = { "any", "number", "string", "bool", "bytes" } },
        }
    end,
}
