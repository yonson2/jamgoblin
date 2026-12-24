# Art tools

Python 3.11+ with Pillow. The picks and their dates are in `models.toml` and `docs/research/models.md`.

| Tool | Job | Network |
|---|---|---|
| `image.py` | Makes images through OpenRouter. Checks and records the step's spend. | Yes, paid |
| `crew.py` | Cuts the ink goblins of `art-src/brand/crew/` into pictures for the app: plain, with a cream edge, and turned a little for the beat. | No |
| `review.py` | Builds one HTML review page with Approve, Re-roll and a note for each item. | No |
| `blender/digits.py` | The hands of Pec's 3D model, for `art-src/brand/pec/3d/turnaround/build.py` (Blender 5.3). | No |

Key: `OPENROUTER_API_KEY`, from the environment or from `.env`. A tool never prints it.

Spend: every paid call needs `--step 6b|6c|6d`. The caps are $10, $40 and $100. The record is
`out/spend.json`. Pass `--cap <usd>` only after the owner raises a cap.

`out/` is git-ignored. Candidates go to `out/candidates/`. An approved file moves to `art-src/` with its sidecar.

The tools of the clay studio (models, motion, clips) are in the git history, before 2026-12-24.
