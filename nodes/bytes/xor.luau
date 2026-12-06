local xor8 = function(left, right)
    local result = 0
    local place = 1

    for _ = 1, 8 do
        if (left % 2) ~= (right % 2) then
            result = result + place
        end

        left = math.floor(left / 2)
        right = math.floor(right / 2)
        place = place * 2
    end

    return result
end

local label = function(data)
    if data == nil then
        return "no bytes"
    end

    return string.format("%d bytes", #data)
end

return {
    name = "XOR Bytes",
    category = "Bytes",
    inputs = { { "bytes", "bytes" }, { "key", "number" } },
    outputs = { { "bytes", "bytes" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local data = inputs.bytes

        if data == nil or #data == 0 then
            return { bytes = nil, count = 0, ok = false }
        end

        local key = tonumber(inputs.key)

        if key == nil then
            key = tonumber(fields.key or "0") or 0
        end

        key = math.max(0, math.min(255, math.floor(key)))

        local values = {}

        for index = 1, #data do
            values[index] = xor8(data[index], key)
        end

        local out, err = nodera.bytes(values)

        if out == nil then
            print(string.format("xor bytes: %s", tostring(err)))
            return { bytes = nil, count = 0, ok = false }
        end

        return { bytes = out, count = #data, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = label(inputs.bytes), size = 10, color = "#96969a" },
            { type = "text", value = "key", size = 10, color = "#96969a" },
            { type = "number_input", key = "key", value = fields.key or "0" },
        }
    end,
}
