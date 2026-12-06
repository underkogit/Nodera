local function shown(value, depth)
    if type(value) ~= "table" then
        return tostring(value)
    end

    if depth > 2 then
        return "{ ... }"
    end

    local parts = {}

    for index, item in ipairs(value) do
        if index > 32 then
            parts[#parts + 1] = "..."
            break
        end

        parts[#parts + 1] = shown(item, depth + 1)
    end

    return "{ " .. table.concat(parts, ", ") .. " }"
end

return {
    name = "Output",
    category = "Output",
    inputs = { { "value", "any" } },
    outputs = {},
    ui = function(inputs)
        return {
            { type = "text", value = "value: " .. shown(inputs.value, 0) },
        }
    end,
}