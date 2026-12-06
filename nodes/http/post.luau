local TYPES = {
    "application/json",
    "application/x-www-form-urlencoded",
    "text/plain",
    "application/xml",
}

local chunks = function(text, separator)
    local parts = {}
    local rest = text

    while rest ~= "" do
        local at = string.find(rest, separator, 1, true)

        if at == nil then
            parts[#parts + 1] = rest
            break
        end

        parts[#parts + 1] = string.sub(rest, 1, at - 1)
        rest = string.sub(rest, at + #separator)
    end

    return parts
end

local header_table = function(text)
    local headers = {}

    if text == nil or text == "" then
        return headers
    end

    local separator = "\n"

    if string.find(text, "\n", 1, true) == nil then
        separator = ";"
    end

    for _, chunk in ipairs(chunks(text, separator)) do
        local key, value = string.match(chunk, "^%s*(.-)%s*:%s*(.-)%s*$")

        if key ~= nil and key ~= "" then
            headers[key] = value
        end
    end

    return headers
end

return {
    name = "HTTP POST",
    category = "HTTP",
    inputs = { { "url", "string" }, { "body", "string" } },
    outputs = { { "status", "number" }, { "body", "string" }, { "ok", "bool" }, { "error", "string" } },
    evaluate = function(inputs, state, fields)
        local url = inputs.url or fields.url or ""

        if url == "" then
            return { status = 0, body = "", ok = false, error = "no url" }
        end

        local content_type = fields.content_type or TYPES[1]
        local headers = header_table(fields.headers)

        if headers["Content-Type"] == nil and headers["content-type"] == nil then
            headers["Content-Type"] = content_type
        end

        local sent = inputs.body or fields.body or ""

        if type(sent) == "table" then
            sent = table.concat(sent, ",")
        else
            sent = tostring(sent)
        end

        local timeout = tonumber(fields.timeout or "10000") or 10000
        local reply = nodera.http("POST", url, headers, sent, timeout)

        if reply.error ~= nil then
            print(string.format("POST %s: %s", url, reply.error))
            return { status = reply.status, body = "", ok = false, error = reply.error }
        end

        local ok = reply.status >= 200 and reply.status < 400

        return { status = reply.status, body = reply.body, ok = ok, error = "" }
    end,
    ui = function(inputs, state, fields)
        local content_type = fields.content_type or TYPES[1]

        if not table.find(TYPES, content_type) then
            content_type = TYPES[1]
        end

        return {
            { type = "text", value = "url", size = 10, color = "#96969a" },
            { type = "text_input", key = "url", value = fields.url or "" },
            { type = "text", value = "body", size = 10, color = "#96969a" },
            { type = "text_input", key = "body", value = fields.body or "" },
            { type = "text", value = "content type", size = 10, color = "#96969a" },
            { type = "select", key = "content_type", value = content_type, options = TYPES },
            { type = "text", value = "headers (Name: value; Name2: value2)", size = 10, color = "#96969a" },
            { type = "text_input", key = "headers", value = fields.headers or "" },
            { type = "text", value = "timeout, ms", size = 10, color = "#96969a" },
            { type = "text_input", key = "timeout", value = fields.timeout or "10000" },
        }
    end,
}