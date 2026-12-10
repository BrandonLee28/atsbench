<div align="center">

<img src="assets/icon.svg" width="64" height="64" alt="atsbench">

# atsbench

**Deterministic, offline ATS resume benchmarking in a single Rust binary—built for both humans and automated tailoring agents.**

![Rust](https://img.shields.io/badge/runtime-Rust%20%C2%B7%20zero%20deps-e11d48?style=flat-square)
![Offline](https://img.shields.io/badge/execution-100%25%20offline-24292f?style=flat-square)
![Formats](https://img.shields.io/badge/inputs-PDF%20%C2%B7%20DOCX%20%C2%B7%20MD-24292f?style=flat-square)
![Vendors](https://img.shields.io/badge/vendors-Workday%20%C2%B7%20Greenhouse%20%C2%B7%20Ashby-24292f?style=flat-square)

</div>

```text
$ atsbench score resume=resume.pdf jd=posting.txt

PASS · Minimum score 80/100

PASS · workday · 93/100
  Parseability: 100
  Skill coverage: 83
  Title & experience: 100
  Hygiene: 100
  [info] missing_preferred_skill: Preferred skill CI/CD is missing.

PASS · greenhouse · 94/100
  Parseability: 100
  Skill coverage: 83
  Title & experience: 100
  Hygiene: 100

PASS · ashby · 83/100
  Parseability: 100
  Skill coverage: 83
  Title & experience: 66
  Hygiene: 100
  [info] missing_quantified_impact: No quantified accomplishment found in Experience bullets.
```

## Quick Start

```sh
# 1. Build & install
cargo install --path .

# 2. Score a resume against a raw job posting
atsbench score resume=resume.pdf jd=posting.txt

# 3. Guard against AI hallucinations using your verified Master Resume
atsbench score resume=tailored.pdf jd=posting.txt base=master.pdf vendor=greenhouse
```

## Vendor Profiles

`atsbench` evaluates all three ATS archetypes by default (or target one via `vendor=`). Profiles model documented parsing and search behavior and can be customized at runtime with `vendor-file=` and `taxonomy=`.

| Profile | Aliases | Focus | Layout Strictness |
| :--- | :--- | :--- | :--- |
| `workday` | `taleo`, `icims` | Strict linear parsing & exact keyword/title match | Hard-fails multi-column, tables, text boxes, creative headers |
| `greenhouse` | `lever` | Balanced skill coverage, Boolean discoverability & hygiene | Warns/penalizes layout traps (-15 pts) |
| `ashby` | — | Tech stack depth & quantified impact signals | Most tolerant of modern layouts (-5 pts) |

## Use with AI Agents

`atsbench` is designed to drop directly into an automated resume-tailoring loop:

- **Auto-JSON when piped**: Redirected stdout emits deterministic JSON; interactive terminals show a human summary. Override with bare `json` or `human`.
- **Exit-code control**: `0` = pass (all selected vendors met `min=` with zero blockers), `1` = fail, `2` = invalid input or I/O error.
- **Anti-hallucination guardrail (`base=`)**: Pass your verified Master Resume to flag fabricated employers, altered dates, or unverified skills as `blocker` diagnostics (and rephrased titles as `warning`).
- **Drop-in agent skill**: Point your agent harness at [skills/atsbench/SKILL.md](skills/atsbench/SKILL.md) for the full *tailor → score → inspect → refine* protocol.

<details>
<summary><strong>CLI Commands &amp; Flags Reference</strong></summary>

`atsbench` uses flat Obsidian-style `key=value` parameters and bare switches (`-h`/`--help` and `-V`/`--version` also work):

```sh
atsbench score resume=<file> (jd=<file|-> | jd-spec=<file|->) [base=<master-resume>] [vendor=<name|alias|all>] [min=80] [vendor-file=<json>] [taxonomy=<json>] [json|human]
atsbench parse resume=<file> [json|human]
atsbench jd file=<file|-> [taxonomy=<json>] [json|human]
atsbench vendors [json|human]
```

- Supported resume formats: `.pdf`, `.docx`, `.md`, and plain text (binary layout checks are marked `skipped` for Markdown/plain text).
- Pass `-` to `jd=` or `jd-spec=` to read from stdin.
- Score reports show the Job Spec used for scoring (`job_spec` in JSON). When the spec lists no skills, skill coverage is shown as “Not assessed” (`null` in JSON) and the remaining category weights are rescaled. Raw postings that yield no skills also produce a warning.

</details>

<details>
<summary><strong>Structured Job Spec JSON Schema (<code>jd-spec=</code>)</strong></summary>

When an agent has already parsed a job posting, pass exact requirements via `jd-spec=` to eliminate offline heuristic noise. Only `target_title` is required; all other fields are optional:

```json
{
  "target_title": "Software Engineer",
  "required_skills": ["TypeScript", "Kubernetes", "PostgreSQL"],
  "preferred_skills": ["Rust"],
  "min_years_experience": 4,
  "education": "Computer Science"
}
```

</details>

<details>
<summary><strong>Determinism &amp; Reproducibility Notes</strong></summary>

- 100% offline with zero network or LLM calls—repeated runs on the same inputs produce byte-identical JSON.
- Open-ended roles count through the latest explicit date in the Resume so scores never drift over time.
- Overlapping employment roles count once toward the experience floor.

</details>
