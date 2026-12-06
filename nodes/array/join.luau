return {
    name = "Array Join",
    category = "Array",
    inputs = { { "list", "list" } },
    outputs = { { "text", "string" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local parts = {}

        for _, item in ipairs(list) do
            parts[#parts + 1] = tostring(item)
        end

        local ok = inputs.list ~= nil or (fields.items or "") ~= ""

        return { text = table.concat(parts, fields.glue or ","), ok = ok }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "glue", size = 10, color = "#96969a" },
            { type = "text_input", key = "glue", value = fields.glue or "," },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}