# Dual Job Spec input (raw Job Posting and structured Job Spec)

`atsbench` accepts either a raw **Job Posting** (parsed deterministically using heuristics and the **Skill Taxonomy**) or a caller-supplied structured **Job Spec**. Because `atsbench` is strictly offline with no LLM, heuristic JD extraction will always have some ambiguity on quirky job posts; letting an LLM-driven tailoring agent pass a structured **Job Spec** eliminates JD-parsing noise while preserving standalone usability for raw postings.

## Considered Options

- **Raw Job Posting only**: Simpler interface, but forces an already-LLM-powered caller to rely on brittle offline regex/heuristics to distinguish required vs. preferred skills.
- **Structured Job Spec only**: Highest accuracy, but makes manual CLI runs inconvenient without an external parser.
