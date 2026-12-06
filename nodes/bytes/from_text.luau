local label = function(value)
    if value == nil then
        return "no text"
    end

    local text = tostring(value)
    return string.format("%d chars", #text)
end

return {
    name = "Text to Bytes",
    category = "Bytes",
    inputs = { { "text", "string" } },
    outputs = { { "bytes", "bytes" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { bytes = nil, count = 0, ok = false }
        end

        local data, err = nodera.bytes(source)

        if data == nil then
            data, err = nodera.bytes(tostring(source))
        end

        if data == nil then
            print(string.format("text to bytes: %s", tostring(err)))
            return { bytes = nil, count = 0, ok = false }
        end

        if #data == 0 then
            return { bytes = nil, count = 0, ok = false }
        end

        return { bytes = data, count = #data, ok = true }
    end,
    ui = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        return {
            { type = "text", value = label(source), size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
        }
    end,
}
