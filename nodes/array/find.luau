return {
    name = "Array Find",
    category = "Array",
    inputs = { { "list", "list" }, { "value", "any" } },
    outputs = { { "index", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local needle = inputs.value

        if needle == nil then
            needle = nodera.to_list(fields.value, ",")[1]
        end

        if needle == nil then
            return { index = 0, ok = false }
        end

        for position, item in ipairs(list) do
            if item == needle or tostring(item) == tostring(needle) then
                return { index = position, ok = true }
            end
        end

        return { index = 0, ok = false }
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