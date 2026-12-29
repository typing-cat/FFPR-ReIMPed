# Working on this project

Read in this order; each page has one job and none repeats another:

1. `docs/STATUS.md` where each game stands, and what is being done **now**. First and last of every session.
2. `docs/GUIDE.md` how to proceed: which game, which system, which steps.
3. **`CODEREFERENCE.md` how the code is built. Every change keeps to it, bug fixes too**: find the place first,
   fix the rule and not the case, never add a second way of doing something, and run
   `python3 -I tools/discipline.py` before every commit.

To look things up: `MECHANICS.md` the games' rules with their source, `mechanics.json` the numbers ·
`tools/README.md` every test tool · `docs/INTERACTIONS.md` checks where two systems meet ·
`docs/ANDROID.md` phones and the 2nd display · `docs/ff5/`, `docs/ff6/` what those originals are made of ·
`docs/SWEEP.md` what the data uses and ours doesn't handle (generated) · `../reference/` recordings and
screenshots of the originals (never in git).

Rules that hold everywhere:

- Never use save games to reach a part of a game; start a new game and set the
  state (`tools/README.md`, Cases). Never write to the owner's saves.
- One engine for six games: check a shared fix in all six.
- Numbers come from the data or a recording. A guess is marked `estimated`.
- Commit, push or publish only when asked. Pushing checked work to the working branch has been asked for;
  merging to `main`, releases and publishing are asked for each time.
- Merge locally (`git merge --no-ff`), never on GitHub: that puts a private address into the commit.
- Nothing taken from the games goes into git.
