local escape_pattern = function(value)
    return (string.gsub(value, "([%(%)%.%%%+%-%*%?%[%]%^%$])", "%%%1"))
end

local escape_replacement = function(value)
    return (string.gsub(value, "%%", "%%%%"))
end

return {
    name = "Text Replace",
    category = "Text",
    inputs = { { "text", "string" } },
    outputs = { { "text", "string" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local source = inputs.text

        if source == nil then
            source = fields.text
        end

        if source == nil then
            return { text = "", ok = false }
        end

        local text = tostring(source)
        local pattern = fields.pattern or ""

        if pattern == "" then
            return { text = text, ok = true }
        end

        local replaced = string.gsub(
            text,
            escape_pattern(pattern),
            escape_replacement(fields.replacement or "")
        )

        return { text = replaced, ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "pattern", size = 10, color = "#96969a" },
            { type = "text_input", key = "pattern", value = fields.pattern or "" },
            { type = "text", value = "replacement", size = 10, color = "#96969a" },
            { type = "text_input", key = "replacement", value = fields.replacement or "" },
        }
    end,
}
