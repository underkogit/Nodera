local label = function(data)
    if data == nil then
        return "no bytes"
    end

    return string.format("%d bytes", #data)
end

return {
    name = "View Image",
    category = "Output",
    inputs = { { "bytes", "bytes" } },
    outputs = {},
    ui = function(inputs)
        local data = inputs.bytes

        return {
            { type = "text", value = label(data), size = 10, color = "#96969a" },
            { type = "image", bytes = data, height = 120 },
        }
    end,
}
