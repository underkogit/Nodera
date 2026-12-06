local FORMATS = {
    "Auto (BOM)",
    "UTF-8",
    "UTF-16 LE",
    "UTF-16 BE",
    "Windows-1251",
    "CP866",
    "Latin-1",
    "ASCII",
}

local PREVIEW_LIMIT = 4096
local PREVIEW_LENGTH = 48

local label = function(data)
    if data == nil then
        return "no bytes"
    end

    return string.format("%d bytes", #data)
end

local preview = function(data, format)
    if data == nil or #data == 0 or #data > PREVIEW_LIMIT then
        return ""
    end

    local text = nodera.decode(data, format)

    if text == nil then
        return ""
    end

    local short = text:sub(1, PREVIEW_LENGTH):gsub("[%c]", " ")

    if #text > PREVIEW_LENGTH then
        short = short .. "..."
    end

    return short
end

return {
    name = "Bytes to Text",
    category = "Bytes",
    inputs = { { "bytes", "bytes" } },
    outputs = { { "text", "string" }, { "ok", "bool" } },
    evaluate = function(inputs, state, fields)
        local format = fields.format or FORMATS[1]
        local text, err = nodera.decode(inputs.bytes, format)

        if text == nil then
            if inputs.bytes ~= nil then
                print(string.format("decode %s: %s", format, tostring(err)))
            end

            return { text = "", ok = false }
        end

        return { text = text, ok = true }
    end,
    ui = function(inputs, state, fields)
        local format = fields.format or FORMATS[1]

        if not table.find(FORMATS, format) then
            format = FORMATS[1]
        end

        local rows = {
            { type = "text", value = label(inputs.bytes), size = 10, color = "#96969a" },
            { type = "select", key = "format", value = format, options = FORMATS },
        }

        local text = preview(inputs.bytes, format)

        if text ~= "" then
            rows[#rows + 1] = { type = "text", value = text, size = 10, color = "#96969a" }
        end

        return rows
    end,
}
