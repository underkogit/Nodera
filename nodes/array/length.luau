return {
    name = "Array Length",
    category = "Array",
    inputs = { { "list", "list" } },
    outputs = { { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local ok = inputs.list ~= nil or (fields.items or "") ~= ""

        return { count = #list, ok = ok }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}