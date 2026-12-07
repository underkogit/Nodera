local CHOICES = { "yes", "no" }

local pick = function(value, fallback)
    if value == "yes" or value == "no" then
        return value
    end

    return fallback
end

return {
    name = "Run Process",
    category = "Process",
    inputs = { { "command", "string" }, { "args", "list" } },
    outputs = {
        { "code", "number" },
        { "stdout", "string" },
        { "stderr", "string" },
        { "running", "bool" },
        { "ok", "bool" },
    },
    init = function()
        return { process = nil }
    end,
    evaluate = function(inputs, state, fields)
        local command = inputs.command or fields.command or ""

        if command == "" then
            return { code = nil, stdout = "", stderr = "", running = false, ok = false }
        end

        if state.process ~= nil and state.process:running() then
            state.process:kill()
        end

        local args = nodera.to_list(inputs.args or fields.args, " ")
        local process, err = nodera.spawn(command, args, {
            cwd = fields.cwd ~= "" and fields.cwd or nil,
            shell = pick(fields.shell, "no") == "yes",
            wait = pick(fields.wait, "yes") == "yes",
            timeout = math.floor(tonumber(fields.timeout or "10000") or 10000),
        })

        if process == nil then
            print(string.format("%s: %s", command, tostring(err)))
            return { code = nil, stdout = "", stderr = "", running = false, ok = false }
        end

        state.process = process

        if process:running() then
            return {
                code = nil,
                stdout = process:stdout(),
                stderr = process:stderr(),
                running = true,
                ok = true,
            }
        end

        local code = process:code()

        return {
            code = code,
            stdout = process:stdout(),
            stderr = process:stderr(),
            running = false,
            ok = code == 0,
        }
    end,
    ui = function(inputs, state, fields)
        return {
            { type = "text", value = "command", size = 10, color = "#96969a" },
            { type = "text_input", key = "command", value = fields.command or "" },
            { type = "text", value = "args", size = 10, color = "#96969a" },
            { type = "text_input", key = "args", value = fields.args or "" },
            { type = "text", value = "working dir", size = 10, color = "#96969a" },
            { type = "file_input", key = "cwd", mode = "open", value = fields.cwd or "" },
            { type = "row", children = {
                { type = "text", value = "shell", size = 10, color = "#96969a" },
                { type = "text", value = "wait", size = 10, color = "#96969a" },
            } },
            { type = "row", children = {
                { type = "select", key = "shell", value = pick(fields.shell, "no"), options = CHOICES },
                { type = "select", key = "wait", value = pick(fields.wait, "yes"), options = CHOICES },
            } },
            { type = "text", value = "timeout, ms", size = 10, color = "#96969a" },
            { type = "number_input", key = "timeout", value = fields.timeout or "10000" },
        }
    end,
}
