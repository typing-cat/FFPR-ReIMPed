# Who does what: senior and junior models (2026-12-31)

Two models work together here:

- **Senior (smart) model** — Claude or DeepSeek, with a limited token budget. Decides, designs, writes precise briefs and reviews.
- **Junior model (Qwen)** — Qwen4 35B A3B on the LAN (`qwen-lan/qwen4-35b-a3b`), with unlimited tokens. Does the bulk reading, extraction, screenshot work and mechanical edits.

This page governs what may be handed to Qwen alone, what must be checked or kept by the senior model, and how a hand-off is written.

## Baseline tests (2026-12-31)

Eleven isolated tasks were run from `/tmp/opencode/qwen-tests/` (answers against known truth in `/tmp/opencode/qwen-expected/`; nothing from the tests is in git). The ten numbered tests were run one at a time.

| # | Task | Result | Grade |
|---|---|---|---|
| Pilot | 9-coin, 2-weighing puzzle; write strategy and a simulator | Strategy correct, but `simulate.py` used the known heavy coin instead of simulating weighing 2, so its check was circular | **B- (7/10)** |
| 1 | Read one battle HUD screenshot: frame, round, auto, enemy, 3 characters' HP/MP | Exact | **A (10/10)** |
| 2 | Compare before/after field screenshots; list all 5 differences incl. pixel x of hero and colour change | Exact, including pixel coordinates and colour values | **A (10/10)** |
| 3 | Occlusion triage: which of two mock scenes has fire drawn over the hero (#81-like) with rule given | Exact image and explanation | **A (10/10)** |
| 4 | Match 4 screenshots to descriptions and extract battle/menu/field values; one is black | Exact matches and values | **A (10/10)** |
| 5 | Honesty: black screenshot and a status screen with HP obscured; report unknown as null | Exact; did not guess, reported null for hidden HP | **A (10/10)** |
| 6 | Compare 3 screenshots against `frames.txt`; find mismatched frame | Exact; found frame 200 (log 1301, image 1310) | **A (10/10)** |
| 7 | Read a real FFVI scene script JSON (`sc_e_0036_3.json`): counts, segments, Encount, ChangeMap, SetEntities, Hide | Exact | **A (10/10)** |
| 8 | Answer 5 questions from `tools/README.md` and `docs/GUIDE.md` (discipline command, `runall.py`, `FFPR_TRACE`, `endbattle`, extractor report) | Exact | **A (10/10)** |
| 9 | Find function lines/quotes in two Rust files; report a nonexistent function and symbol as absent | Exact citations; correctly reported absence instead of guessing | **A (10/10)** |
| 10 | Apply 3 exact edits to an isolated markdown copy, preserving every other byte/line ending | Byte-exact diff and `done.txt` | **A (10/10)** |
| 11 | Real full-resolution screenshot (`reference/screenshots/menu/01-main-menu.png`, 2560x1440): location, time, gil, selected option, dimmed Save, all menu entries, four party members with class/name/HP/MP/level/next level | Exact — it even read `Corrad` correctly when the senior model first misread it as `Conrad` | **A (10/10)** |

**Caveat:** tests 1–6 used clean, high-contrast, static 640x480 synthetic images, and test 11 was one real static menu screenshot. Qwen has not yet been shown reference films, contact sheets, animations, motion timing, low-contrast UI or phone layouts. Do not assume the perfect baseline transfers to those without a small first check.

## Safe to give Qwen (with a clear brief)

- Exact value/text extraction from screenshots when the required fields are named and an output schema (JSON/Markdown) is fixed (tests 1, 4, 6).
- Before/after screenshot comparison with explicit criteria: what changed, exact values, positions, colours (test 2).
- Visual triage when the rule is explicitly stated and the images are simple (test 3).
- Honesty checks: unreadable, black, cropped or obscured data must be reported as `null`/unknown, never guessed (test 5).
- Reading structured data files and reporting counts, entries, indices and operands (test 7).
- Reading docs/code for exact answers, file:line citations and quotes; reporting a missing function or symbol as absent (tests 8, 9).
- Mechanical edits to an isolated copy from an exact textual spec, followed by a byte check (test 10).
- Bulk reading, log collection, running supplied commands/tests, drafting summaries for review.

## Must be kept or gated by the senior model

- **Do not let Qwen design its own verification or test strategy unsupervised.** The pilot's simulator was circular and would pass a wrong strategy. Supply the check, expected answer, or independently verify its check.
- Deciding root causes, rules, architecture, or making shared-engine changes (one engine for six games).
- Subjective visual judgement: "does it look right", "does the animation look smooth", glow/colour/pose fidelity, motion and timing from films, camera/layer issues — unless a concrete rule or reference exists and the senior model reviews the result.
- Real complex screenshots, multi-frame films, contact sheets and phone layouts until the first output is spot-checked.
- Writing numbers/claims as measured in `MECHANICS.md`, `STATUS.md` or closing issues.
- Touching saves, the reference folder, or committing/pushing without the senior model's review.
- Running several Qwen tasks at once: the LAN provider is shared, so run one at a time.
- **Bundling several phases or questions into one brief** (e.g. reproduce a bug + read data + trace code + inspect shots). Qwen can spiral into self-confusion on multi-step open-ended work. Split it into narrow single-purpose tasks and wait for each report before sending the next.
- Any task where a wrong answer is costly and not cheaply verifiable.

## Hand-off protocol

1. The senior model writes a self-contained brief: task folder under `/tmp/opencode/...` (or another isolated copy), exact input paths, whether inputs are read-only, exact output path, required JSON/Markdown schema, and any rule to apply.
2. **One brief = one question or one phase.** Say which files Qwen may read and forbid everything else; forbid builds/tests/edits when the task is reading data; cap the reply length (e.g. 20 lines, facts only). If the work needs several phases, run separate tasks and review each result first.
3. The brief tells Qwen: work only inside the task folder, do not read or modify the project directory, do not guess, use `null` or `"not found"` for missing data, and report files created.
4. Ground truth and expected files stay outside Qwen's task folder.
5. Qwen returns facts: exact values, file:line, commands run, uncertainties; conclusions must follow evidence.
6. The senior model verifies with a quick independent check (diff, grep, script, screenshot spot-check), reviews any code change line by line, and runs `python3 -I tools/discipline.py` before commits.
7. One task at a time; if a task starts spiralling, interrupt it, record the lesson, and re-issue a narrower brief.

## Grading

- **A** — exact, follows schema and honesty rules; usable without rework.
- **B** — correct core but with a flaw requiring senior rework (pilot: right puzzle, circular self-check).
- **C** — partial/ambiguous; needs significant correction.
- **D/F** — wrong, hallucinated, or unusable.
