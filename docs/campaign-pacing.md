# Campaign pacing review

The Long Table timings below predate the district expansion. See the
[expanded campaign measurements](expansion-balance.md) for current results.

Run the repeatable builder with `cargo test -p app --lib campaign_pacing -- --ignored --nocapture`. Each adventure starts fresh with the same layout plan on Standard and Hard. The builder places every affordable order as soon as possible, declines optional requests, and takes Pearl Spit in The Salt Kings. It has perfect knowledge of the layout and does not adapt when money runs out. The cutoff is 120 simulated months per adventure, including time overseas.

One simulated day takes one second at 1×. Each month lasts 40 days. These figures exclude player planning, reading, and pauses. They measure how quickly the simulation allows progress, not expected playtime or player win rates.

| Adventure | Standard days per episode | Hard with the same plan |
| --- | --- | --- |
| First City | 480 | Won |
| The Terraces | 133, 79, 343, 325 | Lost in episode 4 |
| The Vine Road | 1,240 | Lost |
| The Lion of the Hills | 118, 602, 144, 217 | Stalled in episode 2 |
| The Black Sails | 134, 72, 198, 138 | Won |
| The Long Table | 163, 69, 132, 276 | Won |
| The Last Seat | 214, 117, 949 | Lost in episode 2 |
| The Salt Kings | 204, 1, 124, 155, 311, 84, 205, 226 | Won |

The median Standard episode took 163 days. Seven of 29 took under two minutes at 1×. At 3× the median took about 54 seconds. The separate Lean Years challenge was excluded.

## Original recommendations

1. Give **The First Sails** a delivery objective. The builder opened both routes in one day by placing the harbour and paying the entry fees. Move a small salt shipment here, unlock saltworks with the harbour, and use White Gold to test reliable production while the city grows.
2. Make **The Dry Summer** test whether a reserve can last. On Hard, this goal was already complete on entry. Measure the reserve over a month while homes stay occupied. Show a progress counter and allow recovery after a dip.
3. Offer an optional distinction for meeting an economic and a civic target together. For example, supply the islands while retaining food for residents. Keep the introductory city approachable.
4. Check the harder budgets with alternative building orders before raising costs. The fixed plan finished four of eight adventures on Hard. A failed plan does not establish that an adventure is unwinnable.

## After the balance pass

| Adventure | Standard days per episode |
| --- | --- |
| First City | 480 |
| The Terraces | 133, 278, 528, 740 |
| The Vine Road | 1,240 |
| The Lion of the Hills | 118, 721, 191, 809 |
| The Black Sails | 134, 72, 317, 923 |
| The Long Table | 163, 228, 568, 840 |
| The Last Seat | 214, 905, 760 |
| The Salt Kings | 204, 165, 639, 338, 600, 84, 756, 960 |

Across all 29 episodes the median rose from 163 to 480 days. Excluding the eight opening episodes, the median rose from 155 to 600 days. Three episodes still take under two minutes at normal speed, including two short battles. The same four adventures finish on Hard.

The Salt Kings builder now protects its harbour with a dedicated fire and inspection patrol and develops a second district before the raid. Its timings reflect that change as well as the [revised objectives](salt-kings.md). Both island choices have separate tests through victory. First City and The Vine Road keep their original goals.

Use `--adventure adventures/salt-kings.json --demo 26000 --at return:0` to exercise the island return. Choose `return:1` for Reed Sound.
