local part = function(port, field)
    local value = port

    if value == nil then
        value = field
    end

    if value == nil then
        return nil
    end

    return tostring(value)
end

return {
    name = "Text Join",
    category = "Text",
    inputs = { { "a", "string" }, { "b", "string" } },
    outputs = { { "text", "string" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local separator = fields.separator or ""
        local parts = {}
        local first = part(inputs.a, fields.a)
        local second = part(inputs.b, fields.b)

        if first ~= nil then
            parts[#parts + 1] = first
        end

        if second ~= nil then
            parts[#parts + 1] = second
        end

        if #parts == 0 then
            return { text = "", ok = false }
        end

        return { text = table.concat(parts, separator), ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "a", size = 10, color = "#96969a" },
            { type = "text_input", key = "a", value = fields.a or "" },
            { type = "text", value = "b", size = 10, color = "#96969a" },
            { type = "text_input", key = "b", value = fields.b or "" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "" },
        }
    end,
}
