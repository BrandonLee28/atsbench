# Multi-vendor ATS scoring profiles

`atsbench` models ATS behavior through named **Vendor Profiles**—starting with `workday` (aliased as `taleo`, `icims`), `greenhouse` (aliased as `lever`), and `ashby`—and evaluates all bundled profiles by default when no vendor is specified. Because legacy enterprise parsers (Workday/Taleo) and modern workflow platforms (Greenhouse/Ashby) differ materially on layout tolerance and keyword weighting, showing a per-vendor breakdown gives candidates and tailoring agents accurate visibility without forcing a single lowest-common-denominator score.

## Considered Options

- **Single universal strict rubric**: Simpler output, but hides whether a resume fails only legacy linear parsers (e.g., Workday) while already scoring well on modern platforms (e.g., Ashby/Greenhouse).
