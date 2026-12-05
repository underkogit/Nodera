local clamp01 = function(value)
    return math.max(0, math.min(1, value))
end

local label = function(value)
    if value == nil then
        return "value: none"
    end

    return string.format("value: %.3f", value)
end

return {
    name = "Preview",
    category = "Output",
    inputs = { "value" },
    outputs = {},
    ui = function(inputs)
        local value = tonumber(inputs.value) or 0

        return {
            { type = "text", value = label(tonumber(inputs.value)) },
            { type = "bar", value = clamp01(value) },
            -- { type = "separator" },
            -- { type = "row", children = {
            --     { type = "image", source = "assets/logo.png", height = 56 },
            --     { type = "column", children = {
            --         { type = "text", value = "image", size = 11, color = "#969aa4" },
            --         { type = "text", value = "element", size = 11, color = "#969aa4" },
            --     } },
            -- } },
        }
    end,
}
