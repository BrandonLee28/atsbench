<img src="assets/icon.svg" width="64" height="64" alt="">

# atsbench

Created in [T3 Code](https://t3.codes).

## Usage

```sh
cargo build --release
target/release/atsbench parse resume=resume.md
target/release/atsbench jd file=posting.txt json
target/release/atsbench vendors
target/release/atsbench score resume=resume.md jd-spec=role.json min=80
cat role.json | target/release/atsbench score resume=resume.md jd-spec=- json
```

See the [bundled atsbench agent skill](skills/atsbench/SKILL.md) for the
automated tailoring loop and exact CLI syntax.

Output defaults to JSON when stdout is redirected and to a human summary in a
terminal. Append `json` or `human` to choose a format. Exit codes are `0` for
successful parsing or a passing Verdict, `1` for a failing Verdict, and `2` for
invalid input or an I/O error.

A structured Job Spec requires `target_title`. The other fields are optional.

```json
{
  "target_title": "Software Engineer",
  "required_skills": ["TypeScript", "PostgreSQL"],
  "preferred_skills": ["Kubernetes"],
  "min_years_experience": 3,
  "education": "Computer Science"
}
```

The bundled Workday Vendor Profile applies hard-fail gates for empty Resumes,
missing email and phone, and missing required skills. Markdown and plain text
skip binary layout checks. To keep scoring reproducible, open-ended roles
count only through the latest explicit date in the Resume. Overlapping roles
count once toward the experience floor.
