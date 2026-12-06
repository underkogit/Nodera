return {
    name = "Array Get",
    category = "Array",
    inputs = { { "list", "list" }, { "index", "number" } },
    outputs = { { "value", "any" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local index = tonumber(inputs.index or fields.index or "1") or 1

        if index < 0 then
            index = #list + index + 1
        end

        local value = list[index]

        return { value = value, ok = value ~= nil }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "index", size = 10, color = "#96969a" },
            { type = "text_input", key = "index", value = fields.index or "1" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}