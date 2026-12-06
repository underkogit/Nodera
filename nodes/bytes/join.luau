local append = function(values, data)
    if data == nil then
        return
    end

    for index = 1, #data do
        values[#values + 1] = data[index]
    end
end

local label = function(data)
    if data == nil then
        return "none"
    end

    return string.format("%d bytes", #data)
end

return {
    name = "Join Bytes",
    category = "Bytes",
    inputs = { { "a", "bytes" }, { "b", "bytes" } },
    outputs = { { "bytes", "bytes" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local values = {}
        append(values, inputs.a)
        append(values, inputs.b)

        if #values == 0 then
            return { bytes = nil, count = 0, ok = false }
        end

        local data, err = nodera.bytes(values)

        if data == nil then
            print(string.format("join bytes: %s", tostring(err)))
            return { bytes = nil, count = 0, ok = false }
        end

        return { bytes = data, count = #data, ok = true }
    end,
    ui = function(inputs)
        return {
            {
                type = "text",
                value = string.format("a: %s  b: %s", label(inputs.a), label(inputs.b)),
                size = 10,
                color = "#96969a",
            },
        }
    end,
}
