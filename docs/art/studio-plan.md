# Studio art and interaction plan

Codex owns these passes from the Blender source through the running desktop app. Keep the six existing characters, the clay materials, the 30° camera and the scale in [the art style](style.md). The [original room brief](room-brief.md) records the first room build.

The [day and evening rooms](../../art-src/studio/room/NOTES.md), five workstation loops and six idle glances are in the app for review. See the [rebuild instructions](../../tools/art/README.md#studio-workstations).

Pec stays on the rug. A change of state switches the character to the new pose and location at a loop boundary. Visits between stations would need walking poses and foreground layers for the furniture. The easel and monitor keep their studio illustrations until a project supplies a selected image or a game preview. The app has a file list but no such selection yet.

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

Use the existing art tools and sidecars. Check the room with all six characters, including the status and label areas. Run the sprite memory test before adding layers or longer loops. Keep pinned screenshots repeatable. Follow the [project rules](../../AGENTS.md#rules) for UI changes and commits.
