return {
    name = "Split Text",
    category = "Array",
    inputs = { { "text", "string" } },
    outputs = { { "list", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local text = inputs.text or fields.text or ""
        local list = nodera.to_list(text, fields.separator or ",")

        return { list = list, count = #list, ok = text ~= "" }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}