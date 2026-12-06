local integer = function(text, fallback)
    return math.floor(tonumber(tostring(text or "")) or fallback)
end

local clamp = function(value, low, high)
    return math.max(low, math.min(high, value))
end

local label = function(data)
    if data == nil then
        return "no bytes"
    end

    return string.format("%d bytes", #data)
end

return {
    name = "Byte Range",
    category = "Bytes",
    inputs = { { "bytes", "bytes" } },
    outputs = { { "slice", "bytes" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local data = inputs.bytes
        local total = 0

        if data ~= nil then
            total = #data
        end

        if total == 0 then
            return { slice = nil, count = 0, ok = false }
        end

        local offset = clamp(integer(fields.offset, 0), 0, total)
        local length = integer(fields.length, 0)
        local count = clamp(length > 0 and length or total - offset, 0, total - offset)
        local values = {}

        for index = 1, count do
            values[index] = data[offset + index]
        end

        local slice, err = nodera.bytes(values)

        if slice == nil then
            print(string.format("byte range: %s", tostring(err)))
            return { slice = nil, count = 0, ok = false }
        end

        return { slice = slice, count = count, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = label(inputs.bytes), size = 10, color = "#96969a" },
            { type = "row", children = {
                { type = "text", value = "offset", size = 10, color = "#96969a" },
                { type = "text", value = "length", size = 10, color = "#96969a" },
            } },
            { type = "row", children = {
                { type = "number_input", key = "offset", value = fields.offset or "0" },
                { type = "number_input", key = "length", value = fields.length or "0" },
            } },
        }
    end,
}
