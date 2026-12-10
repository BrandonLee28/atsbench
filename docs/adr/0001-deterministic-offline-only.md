# Deterministic and offline-only evaluation

`atsbench` performs strictly deterministic, offline evaluation with no built-in LLM judge or network calls. Reproducible scores, zero API cost, and fast execution let an external tailoring agent (such as a Grok bot) iterate in a tight loop and apply its own semantic reasoning on top of the structured diagnostics.

## Considered Options

- **Built-in optional LLM/semantic judge**: Rejected to keep `atsbench` fast, deterministic, zero-cost, and free of API-key management; the calling agent is already an LLM and can perform semantic judgment directly on top of `atsbench` output.
