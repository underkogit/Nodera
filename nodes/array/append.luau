return {
    name = "Array Append",
    category = "Array",
    inputs = { { "list", "list" }, { "value", "any" } },
    outputs = { { "list", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local added = inputs.value

        if added == nil then
            added = nodera.to_list(fields.value, ",")[1]
        end

        if added ~= nil then
            list[#list + 1] = added
        end

        return { list = list, count = #list, ok = added ~= nil }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "value", size = 10, color = "#96969a" },
            { type = "text_input", key = "value", value = fields.value or "" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}