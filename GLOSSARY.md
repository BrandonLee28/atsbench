# atsbench

Deterministic, offline evaluation of candidate resumes against job requirements and vendor-specific Applicant Tracking System (ATS) behaviors.

## Language

### Documents

**Resume**:
A candidate document submitted for evaluation against a **Job Spec**.
_Avoid_: CV, application, profile

**Master Resume**:
The canonical, verified **Resume** representing a candidate's true work history, skills, and dates, used as the baseline for truthfulness checks.
_Avoid_: Base CV, source resume, ground truth

**Tailored Resume**:
A **Resume** adapted for a specific **Job Posting** and optionally compared against a **Master Resume** to detect fabricated claims.
_Avoid_: Custom resume, variant, draft

**Parsed Resume**:
The structured representation extracted from a **Resume**'s raw text and layout, containing contact details, sections, employers, titles, dates, and skills.
_Avoid_: Extracted resume, AST, candidate JSON

**Job Posting**:
The raw, unstructured text of an open role description as published by an employer.
_Avoid_: JD, job ad, listing

**Job Spec**:
The structured set of role requirements—target title, required skills, preferred skills, experience floor, and education—derived from a **Job Posting** or supplied directly by a caller.
_Avoid_: Parsed JD, requirements manifest, rubric input

### Evaluation

**Vendor Profile**:
A named set of parsing strictness rules, hard-fail gates, and scoring weights modeling how a specific ATS vendor evaluates a **Resume**.
_Avoid_: ATS preset, engine, mode

**Skill Taxonomy**:
A curated mapping of canonical skill names to their recognized aliases and abbreviations used during offline matching.
_Avoid_: Keyword list, dictionary, ontology

**Benchmark Report**:
The deterministic output of evaluating a **Resume** against a **Job Spec** under one or more **Vendor Profiles**, containing the **Verdict**, scores, **Parsed Resume**, and **Diagnostics**.
_Avoid_: Audit, score card, result payload

**Verdict**:
The binary pass or fail outcome of a **Benchmark Report**, determined by whether all hard-fail gates clear and the score meets the configured threshold.
_Avoid_: Status, decision, grade

**Diagnostic**:
A single actionable finding in a **Benchmark Report** with a severity (`blocker`, `warning`, or `info`), stable code, category, explanation, and fix hint.
_Avoid_: Issue, error, lint, suggestion
