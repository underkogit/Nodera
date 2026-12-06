local ORDERS = { "Ascending", "Descending" }

local all_numbers = function(list)
    for _, item in ipairs(list) do
        if tonumber(item) == nil then
            return false
        end
    end

    return true
end

return {
    name = "Array Sort",
    category = "Array",
    inputs = { { "list", "list" } },
    outputs = { { "list", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local order = fields.order or ORDERS[1]
        local descending = order == ORDERS[2]
        local less

        if all_numbers(list) then
            less = function(a, b)
                return tonumber(a) < tonumber(b)
            end
        else
            less = function(a, b)
                return tostring(a) < tostring(b)
            end
        end

        if descending then
            local original = less
            less = function(a, b)
                return original(b, a)
            end
        end

        table.sort(list, less)

        local ok = inputs.list ~= nil or (fields.items or "") ~= ""

        return { list = list, count = #list, ok = ok }
    end,
    ui = function(inputs, state, fields)
        local order = fields.order or ORDERS[1]

        if not table.find(ORDERS, order) then
            order = ORDERS[1]
        end

        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "order", size = 10, color = "#96969a" },
            { type = "select", key = "order", value = order, options = ORDERS },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}