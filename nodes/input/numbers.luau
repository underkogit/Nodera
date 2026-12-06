local LIMIT = 64

local filled = function(fields, index)
    local value = fields["value" .. index]

    if value == nil then
        return nil
    end

    local text = tostring(value):match("^%s*(.-)%s*$")

    if text == "" then
        return nil
    end

    return text
end

local last = function(fields)
    for index = LIMIT, 1, -1 do
        if filled(fields, index) ~= nil then
            return index
        end
    end

    return 0
end

local collect = function(fields)
    local values = {}
    local invalid = 0

    for index = 1, last(fields) do
        local text = filled(fields, index)

        if text ~= nil then
            local number = tonumber(text)

            if number == nil or number ~= number then
                invalid = invalid + 1
            else
                values[#values + 1] = number
            end
        end
    end

    return values, invalid
end

local label = function(fields)
    local values, invalid = collect(fields)

    if #values == 0 then
        return "no numbers"
    end

    if invalid > 0 then
        return string.format("%d numbers, %d invalid", #values, invalid)
    end

    return string.format("%d numbers", #values)
end

return {
    name = "Numbers",
    category = "Input",
    inputs = {},
    outputs = { { "text", "string" }, { "count", "number" }, { "bytes", "bytes" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local values, invalid = collect(fields)

        if #values == 0 then
            return { text = "", count = 0, bytes = nil, ok = false }
        end

        local parts = {}

        for index, value in ipairs(values) do
            parts[index] = string.format("%.12g", value)
        end

        return {
            text = table.concat(parts, ", "),
            count = #values,
            bytes = nodera.bytes(values),
            ok = invalid == 0,
        }
    end,
    ui = function(inputs, state, fields)
        local rows = {
            { type = "text", value = label(fields), size = 10, color = "#96969a" },
        }

        for index = 1, math.min(math.max(last(fields) + 1, 1), LIMIT) do
            rows[#rows + 1] = {
                type = "number_input",
                key = "value" .. index,
                value = filled(fields, index) or "",
            }
        end

        return rows
    end,
}
