local label = function(data)
    if data == nil then
        return "none"
    end

    return string.format("%d bytes", #data)
end

local matches = function(data, pattern, start)
    for offset = 1, #pattern do
        if data[start + offset - 1] ~= pattern[offset] then
            return false
        end
    end

    return true
end

local search = function(data, pattern)
    for start = 1, #data - #pattern + 1 do
        if matches(data, pattern, start) then
            return start - 1
        end
    end

    return -1
end

return {
    name = "Find Bytes",
    category = "Bytes",
    inputs = { { "bytes", "bytes" }, { "pattern", "bytes" } },
    outputs = { { "index", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local data = inputs.bytes
        local pattern = inputs.pattern

        if pattern == nil and (fields.pattern or "") ~= "" then
            local text, err = nodera.bytes(fields.pattern)

            if text == nil then
                print(string.format("find bytes: %s", tostring(err)))
                return { index = -1, ok = false }
            end

            pattern = text
        end

        if data == nil or #data == 0 or pattern == nil or #pattern == 0 then
            return { index = -1, ok = false }
        end

        return { index = search(data, pattern), ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = label(inputs.bytes), size = 10, color = "#96969a" },
            { type = "text", value = "pattern", size = 10, color = "#96969a" },
            { type = "text_input", key = "pattern", value = fields.pattern or "" },
        }
    end,
}
