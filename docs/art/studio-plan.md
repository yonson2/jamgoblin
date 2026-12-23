# Studio art and interaction plan

> **Stopped (owner, 2026-12-23):** the owner rejected the 3D studio. The [new screens plan](../designs/new_screens_plan.md) replaces it.

These passes go from the Blender source to the running desktop app. Keep the six existing characters, the clay materials, the 30° camera and the scale in [the art style](style.md). The [original room brief](room-brief.md) records the first room build.

The [day and evening rooms](../../art-src/studio/room/NOTES.md) and all character clips are in the app. See [how to make the clips](../../tools/art/README.md#motion).

Pec works on the rug. Each of the other five characters walks between the idle spot and the workstation when work starts or stops. The nameplate changes at once. The character first ends its movement, then leaves. Opening a project, taking a pinned screenshot or using Reduce motion shows the destination immediately.

All six characters can visit a neighbor. Pec visits Story and Code. Second opinion visits Art and Audio. Each neighbor can also make the return visit. After eight seconds in the Studio, one idle character can walk over to a working neighbor, greet them and walk home. The host stays until the guest leaves. Visits rotate with a 24-second pause between them. The nameplate and click target move with the visitor.

New work for the guest or a request for a decision stops a visit that did not start. A guest on the way ends the visit first. Visits leave the task status unchanged. Reduce motion and pinned screenshots disable visits.

In Assets, select **Show on easel** on a PNG. **Clear easel** restores the original illustration. The monitor shows the latest game screenshot from a passed check. Each surface keeps its studio illustration if the project image is missing or cannot load.

## 1. Make the room easier to read

- Give the room more space. Use compact navigation, the project title and a direct way to talk to Pec.
- Replace repeated idle text and floating badges with small nameplates. Show the task for active work. Make the next decision a specific action. Keep failed checks and paused runs visible.
- Make the character and nameplate one keyboard and pointer target. Keep the important status available to screen readers and in reduced motion.
- Check busy, idle, waiting and failure screens in both themes. Verify that long task names, a short window and the top crop leave the characters readable.

## 2. Connect the characters to their workstations

Start with Art painting on the easel. Use the same camera for the room, the character and the brush. Test one full stroke, from lifting the brush to touching the canvas and pulling away. Check the grip, the contact point, the planted feet and which objects cover one another in every frame.

Use the result to plan Code typing at the computer, Audio playing the keyboard, Story writing at the desk and Second opinion testing the arcade cabinet. Keep Pec on the rug while testing the other stations. Explore visits between stations after the paths and foreground objects work.

## 3. Add atmosphere and character

- Try an evening render with light from the desk lamp, candle and screens. Compare the room and characters together against the daytime scene.
- Vary idle gestures and glances. Test a small amount of room motion, such as a candle flicker or steam from a mug. Let the director turn motion off.
- Explore project artwork on the canvas and a game preview on the monitor when the app model supplies suitable media. Keep a default scene for a new project.

## Checks for each pass

Use the existing art tools and sidecars. Check the room with all six characters, including the status and label areas. Keep pinned screenshots repeatable. Follow the [project rules](../../AGENTS.md#rules) for UI changes and commits.
