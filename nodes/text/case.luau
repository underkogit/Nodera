local MODES = { "lower", "upper", "trim" }

return {
    name = "Text Case",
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
        local mode = fields.mode

        if mode == nil or not table.find(MODES, mode) then
            mode = MODES[1]
        end

        if mode == "upper" then
            return { text = string.upper(text), ok = true }
        end

        if mode == "trim" then
            local trimmed = string.match(text, "^%s*(.-)%s*$")
            return { text = trimmed, ok = true }
        end

        return { text = string.lower(text), ok = true }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "text", size = 10, color = "#96969a" },
            { type = "text_input", key = "text", value = fields.text or "" },
            { type = "text", value = "mode", size = 10, color = "#96969a" },
            { type = "select", key = "mode", value = "lower", options = MODES },
        }
    end,
}
