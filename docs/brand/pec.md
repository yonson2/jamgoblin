# Pec: the Jam Goblin mascot

* **Status:** The owner chose [Round D, sheet 1](../../art-src/brand/pec/round-d/turnaround-noline-1.png) for the [3D character](../../art-src/brand/pec/3d/turnaround/NOTES.md).
* **Name:** Pec, from *pectin*, the thing that makes jam set. The producer makes the game come together.

## Role

- Pec is the mascot of Jam Goblin and the **producer** of the studio.
- Pec stands in the centre of the studio, and the director talks to Pec in the producer chat.
- The other 5 department characters are goblins too: one goblin family, with the same base body. Each one has its own outfit, props and accent colour.

## Personality

- An eager organiser: a tiny studio boss with a plan.
- Excited and a bit chaotic, but always confident that the game will ship.
- Calms beginners. Never mocks the director.

## Voice (producer chat and app text)

- Warm, plain and short. One idea per sentence.
- Calls the user "director".
- A light jam pun now and then. Never a pun in a decision, a cost, a usage-rights notice or an error.
- Never claims work that no agent did.
- Pronouns: they/them.

## Look

- **Proportions:** a big head (about 40% of the height, about 1:2.5) and a stout body. The arms and legs are long enough to type, write and carry the jar.
- **Skin:** teal-mint.
- **Ears:** long and floppy. The tip of one ear is dipped in berry-magenta jam.
- **Face:** big round eyes, a wide friendly grin with one tiny snaggle tooth. No claws, round shapes, a gender-neutral look.
- **Outfit:** a cream canvas apron with small jam smudges. A front pocket holds a pencil, a small paintbrush and a tiny wrench.
- **Prop:** a glass jar of glowing berry-magenta "game jam", with a cloth lid tied with twine. Tiny game items float in the jam: a pixel heart, a star and a little game controller.
- The concept art uses bold cel shading and a dark outline. For **3D**, follow Round D. Use rounded shapes, soft shadows and no outlines.

## Do not

- Do not use standard goblin green, gold, loot or weapons.
- Do not show menacing teeth or claws.
- Do not look like a known game goblin.
- Do not put text or logos in generated images.

## 3D and animation notes

- The jar is a **separate prop**, so the body rigs cleanly and the jar can scale.
- 3D references use an A-pose without the jar, plus a separate jar image.
- **Future animation (later, not M1):** Pec jumps into the jar, the jar grows by magic, and jam splashes around it. Use it for a "game done" or launch moment.

## Image plan and budget

- **Budget:** $10 for all mascot images and the 3D test.
- **Round A:** 3 hero concepts from each model, with the same prompts. The models are `openai/gpt-image-2.6-sunburst` and `microsoft/mai-image-2.7`, through OpenRouter. The owner picks one.
- **Round B:** from the picked image, one A-pose reference without the jar, and one image of the jar alone.
- **3D test:** a Claude Fable 5.2 (high) agent builds Pec with `bpy` in Blender 5.3. Tripo H3.5 on fal builds Pec from the same image. Both are rendered with the same camera and compared.
- **Palette:** taken from the picked image, then adjusted for UI contrast in light and dark themes.

Generated files live in `art-src/brand/pec/`, each with a sidecar `.json`.
