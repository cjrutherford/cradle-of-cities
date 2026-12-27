# When does a city need another district?

## What players found in Zeus and Poseidon

The [Citadel of Poseidon block archive](https://poseidon.biancavanschaik.nl/blocks.html)
credits the Zeus Heaven discussion “My Favorite Housing Blocks” for many plans.
The original thread was inaccessible during this review. The preserved
[Jobusos design](https://poseidon.biancavanschaik.nl/blocks/jobusos_townhouse.html)
fits 2,400 residents in 40 fully developed townhouses, with two cultural
buildings outside the block. An efficient player can beat a population target
with fewer districts than a designer expects.

The [Birth of Atlantis walkthrough](https://poseidon.biancavanschaik.nl/walkthroughs/p_birth_atlantis.html)
describes three successive capital episodes. Total population rises from
1,000 to 1,500 to 2,000. The number of people who must live at or above
a specified housing grade rises from 500 to 1,000 to 1,500 while the grade
also increases. The author recommends another block by episode three and
reserving central land for a future hippodrome. That is one winning strategy.

The [Athens walkthrough](https://poseidon.biancavanschaik.nl/walkthroughs/athens_ages.html)
recommends a second common district in episode two to staff elite services and
a warship. A [Poseidon player on Steam](https://steamcommunity.com/app/566050/discussions/0/5750503966478661565/)
reports a similar competition for land between workers' homes, universities
and estates needed to support soldiers.

Players also describe [separate production and service roads](https://www.reddit.com/r/impressionsgames/comments/edg3ad/)
and [local depots to shorten journeys](https://www.reddit.com/r/impressionsgames/comments/1r3li4z/).
These are player observations. Our network requires road connections, so
strategies involving disconnected stores do not transfer directly.

## Before the district expansion

* The [River Quarter](river-quarter.md) free-play benchmark supports 704 people,
  281 workers and 164 jobs. That leaves 117 workers before expansion.
  This is a Greek benchmark. Egyptian farms and services have their own costs.
* The Egyptian capital population requirements peak at 300, 320 or 480 before
  the finale. The final 900, 960 and 1,050 targets need only 21, 22 and 24
  full houses respectively at 44 residents per house. Those are lower bounds.
  The twenty-home quality check counts structures at a level, regardless of occupancy.
* The [campaign builder](../app/src/demo.rs) repeats its loop 52 tiles farther
  south on the same bank. Its victories demonstrate feasibility. They cannot
  establish that the player needs that much land.
* [The simulation](../crates/sim/src/town.rs) counts connected, finished buildings
  toward building goals even when closed. Construction sites offer no jobs.
  The pyramid requires time and supplies but no construction workforce.

## Original playtest proposal for The Six Steps

1. Keep the opening small. At the quarry chapter, let players see a rich
   limestone belt across the river and an inexpensive crossing site. Retain
   a modest local supply so a poor town can recover.
2. Give the obelisk chapter an occupied-housing target and require a sustained
   delivery rate. Tune the flow against measured local production. Check
   whether a quarry beside the starting town can supply the entire chapter.
3. During pyramid construction, draw crews from available labour. Show how
   many workers are missing and let the player reassign them. Measure days
   lost to material shortages separately from days lost to crew shortages.
4. Test the compact starting loop, a dense single-bank expansion and a
   two-bank city. Compare time to completion, workers, stockouts, occupied
   homes by grade and transport distances. A second bank should offer a
   measurable advantage. Keep a clever compact solution viable unless the
   chapter explicitly asks the player to settle the far bank.

Treat the figures above as a baseline. Set new thresholds after measuring
production and employment on Standard and Hard. A longer idle wait alone
would leave the same land unused.

## Results after the district expansion

The [four revised finales](campaign-library.md#growing-beyond-the-first-district)
need 34 to 39 full homes even at maximum occupancy. A player can still build
one dense neighbourhood. Two standard 16-house loops always fall short.
The builder starts a third loop in the final chapter when it has 2,600 cash.
That reserve is a strategy used by the test, not a restriction on players.

The revised towns consume 63 food, 11 linen or fleece and 5 oil per month
per 100 residents who need each good on Standard. The city also has to pay
construction crews. A pyramid can tie up 180 workers for 240 days at full
strength. In The Six Steps, the final chapter requires 24,000 locally grown
food. Earlier harvests cannot complete that goal on entry.

### Quarry comparison

The Six Steps on Standard, measured in days from founding including the
time needed to finance roads and a bridge. These are production milestones.
The quarry chapter also requires two fully staffed quarries and 420 residents.

| Layout | 100 limestone | 200 limestone |
| --- | ---: | ---: |
| One western quarry | 431 | 712 |
| Two sharing the western deposit | 506 | 824 |
| One on each bank | 431 | 596 |

The eastern deposit pays off during the second hundred blocks. The obelisk
and pyramid together need 240. Crossing is useful without a mandatory bridge
objective. The comparison stops at the quarries and measures output before
delivery to the construction site.

### Campaign playthroughs

Each cell lists simulated days per episode in story order. The builder
reloads saves between episodes. No episode began with every objective met.

| Campaign | Standard | Hard |
| --- | --- | --- |
| The Six Steps | 148 / 572 / 1,085 / 2,550 | 147 / 998 / 1,074 / 3,777 |
| The Measure of the Nile | 171 / 206 / 352 / 791 / 2,517 | 212 / 206 / 380 / 2,000 / 3,261 |
| The Long Table | 163 / 225 / 734 / 2,293 | 163 / 393 / 2,039 / 3,873 |
| A Thousand Lamps | 183 / 362 / 1,753 / 3,897 | 183 / 306 / 2,524 / 4,247 |

A Thousand Lamps on Hard finished on day 7,260, sixty days beyond the
original test limit. The probe now allows 192 months (7,680 days). The
four-month victory condition remains in force. The builder made 9,090 oil
against a target of 2,400 by victory. Check in human play whether the last
stretch offers enough choices once the presses are running.

Run the two checks from the project root. Set CAMPAIGN to part of a title
or LEVEL to standard or hard to narrow the second check.

```sh
cargo test -p app --lib -- six_steps_quarry_tradeoff --nocapture
cargo test -p app --lib -- expansion_probe --ignored --nocapture
```

These are deterministic wins with a known layout and seed. They do not
measure human difficulty, prove that every layout works or establish that
the fastest route uses three separate neighbourhoods.
