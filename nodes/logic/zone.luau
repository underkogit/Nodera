return {
    name = "Zone",
    category = "Logic",
    container = true,
    help = "Condition area. Nodes dropped inside run only when run is true. An empty run means true.",
    inputs = { { "run", "bool" } },
    outputs = { { "run", "bool" } },
}
