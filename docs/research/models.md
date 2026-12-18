# Models for the studio art

The dated picks behind `tools/art/models.toml`. Rule of the plan: before a production batch, re-check the
models if the newest section here is older than 14 days.

## 2026-12-18: the 6c pipeline changes

The owner set the step 6c pipeline:
1. One key image of the character, front view, A-pose, made with the generation model below.
2. One turnaround sheet (front, left, back, right) made from the key image with the same model.
3. Codex on GPT-6.3 Astra (high effort) builds the model, the rig and the loops in Blender from the
   turnaround. The owner runs Codex.

So step 6c uses no image-to-3D service, no rigging service and no motion-clip service. The 2026-12-16
picks for those stages (below) stay as a record only.

Reasons, from the Pec build ([3d-character-pipeline.md](3d-character-pipeline.md)):
- Every image-to-3D route needed a clean-up that took longer than a build from the turnaround. The best
  scan (Tripo multiview) had triangle soup, no UVs and no rig.
- Astra built the accepted Pec model, a 52-bone rig and an idle loop in about 1.7 hours.
- The turnaround is the part that fixed the side and back views. Its cost was about $0.05.

## 2026-12-16: image models and the 3D stages

From [2026-12-16-findings.md](2026-12-16-findings.md), sections 8 and 9. Sources: OpenRouter
`GET /api/v1/images/models`, fal `GET /v1/models`, the Artificial Analysis and Arena boards.

### Images

| Role | Model | Price at 1K | Notes |
|---|---|---|---|
| Key images, turnarounds, rooms | `openai/gpt-image-2.6-sunburst`, high, through OpenRouter | about $0.053 | AA text-to-image #1, Arena #2. Made every Pec image that the owner accepted. |
| Edits | `google/nano-banana-3` edit | about $0.034 | Best consistency evidence. Not used by the 3D pipeline. |
| Drafts | MAI-Image-2.7-Flash or FLUX 3 Klein | about $0.01 | Bulk style exploration. |

### 3D stages (record only since 2026-12-18)

| Stage | Pick | Alternates |
|---|---|---|
| Image to 3D | Tripo H3.5 on fal | Meshy 7.5, Hunyuan v3.6, Seed3D 3.0 |
| Auto-rig | Hyper3D Rigging | Tripo rig, Meshy |
| Base clips | Tripo v1.0 presets | HY-Motion text-to-motion |

Mixamo is not used: it has no API, and its terms ban AI/ML use.

### Blender agent

The benchmarks do not test GPT-6.3 Astra, Opus 5.5 or Fable 5.2. The owner chose Astra on 2026-12-17 from
the Pec build. That choice is one data point, not a controlled test.
