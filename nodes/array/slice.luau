return {
    name = "Array Slice",
    category = "Array",
    inputs = { { "list", "list" } },
    outputs = { { "list", "list" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local list = nodera.to_list(inputs.list or fields.items, fields.separator or ",")
        local start = math.floor(tonumber(fields.offset or "1") or 1)
        local want = math.floor(tonumber(fields.length or "0") or 0)
        local result = {}

        if start < 0 then
            start = #list + start + 1
        end

        for position = math.max(start, 1), #list do
            if want > 0 and #result >= want then
                break
            end

            result[#result + 1] = list[position]
        end

        local ok = inputs.list ~= nil or (fields.items or "") ~= ""

        return { list = result, count = #result, ok = ok }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "items", size = 10, color = "#96969a" },
            { type = "text_input", key = "items", value = fields.items or "" },
            { type = "text", value = "offset", size = 10, color = "#96969a" },
            { type = "text_input", key = "offset", value = fields.offset or "1" },
            { type = "text", value = "length", size = 10, color = "#96969a" },
            { type = "text_input", key = "length", value = fields.length or "0" },
            { type = "text", value = "separator", size = 10, color = "#96969a" },
            { type = "text_input", key = "separator", value = fields.separator or "," },
        }
    end,
}