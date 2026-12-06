local label = function(data)
    if data == nil then
        return "no bytes"
    end

    return string.format("%d bytes", #data)
end

return {
    name = "Checksum",
    category = "Bytes",
    inputs = { { "bytes", "bytes" } },
    outputs = { { "sum", "number" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local data = inputs.bytes

        if data == nil or #data == 0 then
            return { sum = 0, count = 0, ok = false }
        end

        local sum = 0

        for index = 1, #data do
            sum = sum + data[index]
        end

        return { sum = sum, count = #data, ok = true }
    end,
    ui = function(inputs)
        return {
            { type = "text", value = label(inputs.bytes), size = 10, color = "#96969a" },
        }
    end,
}
