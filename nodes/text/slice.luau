local width = function(byte)
    if byte < 0x80 then
        return 1
    end

    if byte < 0xE0 then
        return 2
    end

    if byte < 0xF0 then
        return 3
    end

    return 4
end

local starts = function(text)
    local list = {}
    local at = 1

    while at <= #text do
        list[#list + 1] = at
        at = at + width(string.byte(text, at))
    end

    return list
end

return {
    name = "Text Slice",
    category = "Text",
    inputs = { { "text", "string" } },
    outputs = { { "text", "string" }, { "count", "number" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { text = "", count = 0, ok = false }
        end

        local text = tostring(source)
        local list = starts(text)
        local total = #list
        local offset = math.max(1, math.floor(tonumber(fields.offset) or 1))
        local length = math.floor(tonumber(fields.length) or 0)

        if offset > total then
            return { text = "", count = 0, ok = true }
        end

        local last = total

        if length > 0 then
            last = math.min(offset + length - 1, total)
        end

        local from = list[offset]
        local to = (list[last + 1] or (#text + 1)) - 1

        return {
            text = string.sub(text, from, to),
            count = last - offset + 1,
            ok = true,
        }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            {
                type = "row",
                children = {
                    { type = "text", value = "offset", size = 10, color = "#96969a" },
                    { type = "text", value = "length", size = 10, color = "#96969a" },
                },
            },
            {
                type = "row",
                children = {
                    { type = "number_input", key = "offset", value = fields.offset or "1" },
                    { type = "number_input", key = "length", value = fields.length or "0" },
                },
            },
        }
    end,
}
