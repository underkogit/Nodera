local width = function(byte)
    if byte < 0x80 then
        return 1
    end

    if byte < 0xE0 then
        return 2
    end

    if byte < 0xF0 then
        return 3
    end

    return 4
end

local count_chars = function(text)
    local chars = 0
    local at = 1

    while at <= #text do
        at = at + width(string.byte(text, at))
        chars = chars + 1
    end

    return chars
end

return {
    name = "Text Length",
    category = "Text",
    inputs = { { "text", "string" } },
    outputs = { { "chars", "number" }, { "bytes", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { chars = 0, bytes = 0, ok = false }
        end

        local text = tostring(source)

        return { chars = count_chars(text), bytes = #text, ok = true }
    end,
    ui = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text or ""
        end

        return {
            {
                type = "text",
                value = string.format("%d bytes", #tostring(source)),
                size = 10,
                color = "#96969a",
            },
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
        }
    end,
}
