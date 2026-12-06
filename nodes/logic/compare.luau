local value_of = function(input, field)
    local number = tonumber(input)

    if number == nil then
        number = tonumber(field)
    end

    return number or 0
end

local label_of = function(a, op, b, result)
    return string.format("%s %s %s = %s", tostring(a), op, tostring(b), tostring(result))
end

return {
    name = "Compare",
    category = "Logic",
    help = "Compares two numbers. An unlinked input falls back to its field.",
    inputs = { { "a", "number" }, { "b", "number" } },
    outputs = { { "result", "bool" }, { "text", "string" } },
    evaluate = function(inputs, state, fields)
        local a = value_of(inputs.a, fields.a)
        local b = value_of(inputs.b, fields.b)
        local op = fields.op or "=="
        local result = false

        if op == "==" then
            result = a == b
        elseif op == "!=" then
            result = a ~= b
        elseif op == "<" then
            result = a < b
        elseif op == "<=" then
            result = a <= b
        elseif op == ">" then
            result = a > b
        elseif op == ">=" then
            result = a >= b
        end

        return { result = result, text = label_of(a, op, b, result) }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "a", size = 10, color = "#96969a" },
            { type = "number_input", key = "a", value = fields.a or "" },
            { type = "text", value = "b", size = 10, color = "#96969a" },
            { type = "number_input", key = "b", value = fields.b or "" },
            { type = "select", key = "op", value = fields.op or "==", options = { "==", "!=", "<", "<=", ">", ">=" } },
        }
    end,
}
