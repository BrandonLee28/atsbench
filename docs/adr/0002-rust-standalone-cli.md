# Rust standalone CLI binary

`atsbench` is implemented in Rust and distributed as a single standalone CLI binary with pure-Rust PDF/DOCX extraction (no runtime or C-library dependencies). This minimizes startup overhead and environment fragility when invoked repeatedly by automated agents.

## Considered Options

- **TypeScript (Node/Bun)** or **Python**: Larger PDF/NLP ecosystems, but add runtime/dependency management overhead inside agent environments.
