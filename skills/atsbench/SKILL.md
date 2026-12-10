---
name: atsbench
description: Tailor and benchmark a resume for an ATS using a Job Posting or Job Spec, Vendor Profile diagnostics, and a verified Master Resume.
---

# Tailor and benchmark a resume

1. Use the Job Posting to tailor the Resume from verified experience in the Master Resume. Pass `base=<master-resume>` on every scoring run. Never invent skills, employers, or employment dates. Rephrase a title only when it accurately describes the verified role.
2. Run `atsbench score` with `json`. Supply exactly one of `jd=` for a raw Job Posting or `jd-spec=` for a structured Job Spec. Select the target Vendor Profile when known. The default evaluates all bundled profiles.
3. Read each `vendors[].diagnostics` list in priority order (blocker, warning, info). Use `fix_hint` and `parsed_resume` to correct truthfulness, extraction, and matching problems. Check title rephrasing warnings against the verified role. Exit `2` means you need to inspect stderr and correct the command or input.
4. Edit the Tailored Resume and re-score with the same Job Spec or Job Posting, Master Resume, Vendor Profile, and threshold until exit `0`. If the verified experience cannot meet the requirements, report the remaining gaps. Score the final PDF or DOCX before delivery to catch layout issues.

## CLI syntax

Use flat `key=value` parameters and bare output switches. Square brackets denote optional arguments, and angle brackets denote values to replace.

| Command | Arguments |
| --- | --- |
| `score` | `resume=<file> (jd=<file\|-> \| jd-spec=<file\|->) [base=<master-resume>] [vendor=<name\|alias\|all>] [min=<0–100>] [vendor-file=<json-file>] [taxonomy=<json-file>] [json\|human]` |
| `parse` | `resume=<file> [json\|human]` |
| `jd` | `file=<file\|-> [taxonomy=<json-file>] [json\|human]` |
| `vendors` | `[json\|human]` |

Resume files may be PDF, DOCX, Markdown, or plain text. Use `-` to read a Job Posting or Job Spec from stdin. The output defaults to JSON when stdout is redirected and to a human summary in a terminal.

| Exit | Meaning |
| --- | --- |
| `0` | Every selected Vendor Profile cleared its hard-fail gates and met the minimum score (default `80`), or an inspection command completed successfully. |
| `1` | At least one selected Vendor Profile failed. Read the Benchmark Report on stdout. |
| `2` | Invalid input or execution error. Read stderr. |

## Structured Job Spec

Supply a JSON object using these exact field names. Unknown fields are rejected.

| Field | Accepted value |
| --- | --- |
| `target_title` | Required string containing text. |
| `required_skills` | Optional array of strings containing text. Defaults to `[]`. |
| `preferred_skills` | Optional array of strings containing text. Defaults to `[]`. |
| `min_years_experience` | Optional finite nonnegative number, including decimals. Omit or use `null` for no minimum. |
| `education` | Optional string containing text. Omit or use `null` for no requirement. |

Text values are trimmed. An empty or whitespace-only string is invalid.

```json
{
  "target_title": "Software Engineer",
  "required_skills": ["TypeScript", "Kubernetes", "PostgreSQL"],
  "preferred_skills": ["Rust"],
  "min_years_experience": 4,
  "education": "Computer Science"
}
```

## Runnable examples

Run these from the repository root with `atsbench` on PATH. In order, the commands return a passing Benchmark Report, a failing Benchmark Report, a Parsed Resume, an extracted Job Spec, a list of Vendor Profiles, and a usage error on stderr. The exit codes are `0`, `1`, `0`, `0`, `0`, and `2`.

```sh
atsbench score resume=tests/fixtures/truthful-tailoring.txt jd-spec=tests/fixtures/strong.json base=tests/fixtures/resume.md vendor=greenhouse json
atsbench score resume=tests/fixtures/calibration-columns.pdf jd=tests/fixtures/raw-strong.txt vendor=workday json
atsbench parse resume=tests/fixtures/resume.md json
atsbench jd file=tests/fixtures/raw-strong.txt json
atsbench vendors json
atsbench score resume=tests/fixtures/resume.md json
```
