# Visual pass for the city, campaign and Studio

Proposal against 5470e80, expanding [the finishing work](2026-12-24-full-game.md#slice-5-making-it-feel-finished).
The aim is to recognize what a town needs at a glance, then discover small
details when zooming in. Keep the warm painted roofs, sunlit plaster and
isometric streets. Give the terrain softer edges and less contrast than the
people working on it. Reserve strong accents for decisions and change.

## First review — one working street

Use the same First City save, camera and zoom for before and after captures.
Include a bend in the road, a row of homes, a seller, a granary, a market and
a wheat field. Capture an empty plot, a placement preview and an occupied
street. Compare at normal play size on phone, tablet and desktop.

- At about 1m08s in the local walkthrough the grass repeats at every tile.
  Lower the contrast inside grass tiles, vary patches across several tiles
  using stable map coordinates, and blend the field margins. Preserve the
  exact boundary of fertile land when the farm tool is active.
- At 1m38s the roofs dominate the porter. Try a small contact shadow under
  each walker, a stronger silhouette around the load and a quieter road.
  Keep the painted figure visible when selected. Vary house details without
  obscuring the difference between housing levels.
- Make the selected tool, footprint and road entrance agree. Use a symbol
  and a short reason on blocked plots so colour alone never decides a move.

Start in app/src/ground.rs, app/src/edges.rs, app/src/draw.rs and app/src/place.rs.
Keep variation cosmetic and independent of the simulation. Review a short
moving clip at all four rotations. Ask a fresh player to find the seller,
trace the road, distinguish the food buildings and place a farm without
zooming. Record mistakes before deciding which changes to extend.

## Follow-through in priority order

1. **Finish the battlefield.** At 2m53s the pale wall blocks obscure the
   gate. Start with a connected wall, gate and tower, then the watch post,
   copper mine, smithy and horse ranch. Use the Black Sails and soldier
   manifests in tools/picturegen and the existing baker. Check corners,
   gate crossings, combat damage and depth from four sides. Distinguish
   opposing units by shield emblem and silhouette as well as colour. Check
   that a selected formation and its facing remain visible in a melee.
   Remove each shipped building exemption in app/src/art.rs as its art
   lands. Preserve fallbacks for custom adventures and older saves.
2. **Make town controls legible.** At 1m53s the books, news, totals and
   toolbar all demand attention. Give the open panel the brightest heading,
   group totals by purpose and collapse routine news while inspecting.
   Keep urgent warnings visible. Test larger text, long translated labels,
   safe areas and thumb access on a narrow landscape phone. Verify that
   closing a panel never places a building underneath it.
3. **Give the campaign a face.** Replace the empty title backdrop with a
   composed view of a working harbour. Use a distinct landscape for each
   adventure and bust portraits for speakers, starting with Theano at
   2m23s. Keep the face clear of captions. Check long dialogue, Skip,
   replay, Begin and the return to moving streets. Reuse adventure picture
   references so creators can supply their own illustrations.
4. **Show creators the result.** Around 3m23s the Studio shows figures
   against a dark field. Add a street-scale preview alongside the enlarged
   sprite, with direction and animation controls. Group picture, sound and
   playtest actions consistently. Import a custom picture, save, reopen,
   playtest and export. Compare its scale and anchor in the exported game.
5. **Add restrained feedback.** Try a puff of dust on a housing upgrade
   and a brief highlight on a completed goal. Provide a static equivalent
   with reduced motion. Stop world effects with the story pause. Leave
   simulation timing and audio unchanged.

## Acceptance and cost

- Keep paired stills and clips locally for the street, battle, briefing,
  books and Studio. Check the actual app viewport, excluding the video's
  added caption strip. Repeat the street on web and a physical Android device.
- Compare atlas size, peak memory, load time and frame time with the same
  baseline build and device. Retain the roadmap's 128 × 128, 1,500-walker
  targets of 30 fps on mid-range Android and 60 fps on desktop. Test with
  sound enabled. Check for stutter while turning and opening a story.
- Run the affected art coverage and Studio round-trip tests. Verify a
  pre-pass save and a custom adventure with missing optional artwork.
  Keep unrelated help, achievements and campaign expansion separate.

## Walkthrough baseline

Equal weighting across the five goals below. This is a design assessment
from walkthrough frames, repository evidence and prior reported checks.
It does not certify release readiness or fresh device performance.

| Area | /10 | Evidence and remaining gap |
| --- | ---: | --- |
| Playable city and campaign | 8 | Working economy, goals, trade and combat. Long campaign balance still needs playtest evidence. |
| Creation and publishing | 9 | Studio edits, playtests and packages adventures with custom media. Export parity across targets needs more evidence. |
| Engineering and portability | 8 | Shared simulation, automated checks and deployed Android build. Busy towns with sound need a current device benchmark. |
| Interface and accessibility | 6 | Useful books and contextual actions. Dense labels compete with news and touch controls. |
| Visual finish | 6 | Recognizable buildings and lively streets. Repeating ground, temporary fortifications and reused story imagery break consistency. |

**Baseline 37/50, or 7.4/10.**

## After the visual pass

| Area | /10 | Evidence and remaining gap |
| --- | ---: | --- |
| Playable city and campaign | 8 | Black Sails can still be played through all four chapters. Balance needs human playtesting. |
| Creation and publishing | 9 | The editor previews turns, steps and anchors. An imported gate matched between playtest and a Linux export. Check other export targets separately. |
| Engineering and portability | 8 | The tablet accepted the update in place. A fresh busy-town benchmark with sound is still due. |
| Interface and accessibility | 7 | Grouped town totals, clearer inspections, reduced motion and selected squad direction markers. Check larger type and narrow landscape screens. |
| Visual finish | 8 | Painted terrain, campaigns, portraits, defenses and troops. Troops and watchmen use four poses per heading. Foreground defenses fade when they cover a gate or soldier. |

**Current assessment 40/50, or 8.0/10.** Check the new walking cycles and squad markers at tablet scale before revising the score.
