local first = function(value)
    local item = nodera.to_list(value, ",")

    return item[1]
end

local taken = function(port, field)
    if port ~= nil then
        return port
    end

    return first(field)
end

return {
    name = "Create List",
    category = "Array",
    inputs = { { "a", "any" }, { "b", "any" }, { "c", "any" } },
    outputs = { { "list", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local separator = fields.separator or ","
        local list = {}

        for _, key in ipairs({ "a", "b", "c" }) do
            local value = taken(inputs[key], fields[key])

            if value ~= nil then
                list[#list + 1] = value
            end
        end

        for _, value in ipairs(nodera.to_list(fields.items, separator)) do
            list[#list + 1] = value
        end

        return { list = list, count = #list, ok = #list > 0 }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "a", size = 10, color = "#96969a" },
            { type = "text_input", key = "a", value = fields.a or "" },
            { type = "text", value = "b", size = 10, color = "#96969a" },
            { type = "text_input", key = "b", value = fields.b or "" },
            { type = "text", value = "c", size = 10, color = "#96969a" },
            { type = "text_input", key = "c", value = fields.c or "" },
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}