# Obsidian-style key=value CLI syntax

`atsbench` uses flat `key=value` parameters and bare boolean switches (e.g., `atsbench score resume=resume.pdf jd=posting.txt vendor=greenhouse json`), inspired by Obsidian CLI, while keeping standard `-h`/`--help` and `-V`/`--version`. This eliminates positional-argument ambiguity and dash-flag clutter, making commands easy for both humans and LLM agents to read and construct reliably.

## Considered Options

- **Standard POSIX `--flag` syntax (`clap`)**: Familiar to Unix CLI users, but more verbose and error-prone when mixing positional inputs with optional overrides in agent-generated commands.
