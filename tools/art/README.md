# Art tools

Python 3.11+ with Pillow. The design is in `docs/designs/jam_goblin.md` (files 44, 48 and 49). The picks and
their dates are in `models.toml` and `docs/research/models.md`.

| Tool | Job | Network |
|---|---|---|
| `image.py` | Key images and turnaround sheets through OpenRouter. Checks and records the step's spend. | Yes, paid |
| `views.py` | Cuts a turnaround sheet into 4 square views at one scale. | No |
| `review.py` | Builds one HTML review page with Approve, Re-roll and a note for each item. | No |
| `placeholder.py` | Writes the placeholder studio art. | No |

Key: `OPENROUTER_API_KEY`, from the environment or from `.env`. A tool never prints it.

Spend: every paid call needs `--step 6b|6c|6d`. The caps are $10, $40 and $100. The record is
`out/spend.json`. Pass `--cap <usd>` only after the owner raises a cap.

`out/` is git-ignored. Candidates go to `out/candidates/<character>/`. An approved file moves to
`art-src/studio/<character>/` with its sidecar.

## Step 6c, for each character

1. `image.py @key-prompt.txt --out out/candidates/<c>/key --step 6c --preset key --n 2 --ref art-src/brand/pec/round-d/turnaround-noline-1.png`
2. The owner picks one key image on the review page.
3. `image.py @turnaround-prompt.txt --out out/candidates/<c>/turnaround --step 6c --preset turnaround --ref <picked key> --ref art-src/brand/pec/round-d/turnaround-noline-1.png`
4. `views.py <sheet>`, then the owner approves the sheet and its views.
5. For a character with props: `image.py @props-prompt.txt --out out/candidates/<c>/props --step 6c --preset turnaround --ref <picked key>`, then the owner approves it.
6. Codex on GPT-6.3 Astra builds the model, the rig and the loops in Blender from the 4 views, with `docs/art/codex-brief.md`.
