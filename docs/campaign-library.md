# Campaign library

Open **Campaigns & adventures** from the title screen or **Games** from a town.
Select **Greece** or **Egypt** to browse that civilization. **All** restores the
full list, including open play and challenges. Opening a campaign shows its
chapters. Back returns to the same selection.

In Studio, set **Civilization** on the adventure that begins a campaign.
Campaigns with the same label share a button. An empty label appears under
**Other** when there are multiple groups.

The eleven campaigns contain 93 episodes. Bread, Wine and Bronze, The Common Crown and The Salt Kings account for the original 29. Choose any of the eight newer campaigns directly from the adventures list. Each keeps its own progress. The challenge on a campaign card describes the story. The difficulty you choose when starting a city still applies.

| Campaign | Episodes | Challenge | First decision |
| --- | ---: | --- | --- |
| [Children of the Forge](../adventures/forge.json) | 9 | Moderate | Place the smithy close to the copper mine. Decide how much of its output to sell to Chalkis once your estates need arms. |
| [The Oracle’s Warning](../adventures/oracle.json) | 8 | Moderate | Stock grain before making offerings. The ash cuts wheat production for eight months. Keep the reserve, population and favour targets together for five months within the deadline. |
| [The Labours of the Crown](../adventures/labours.json) | 10 | Challenging | Trade fleece for the marble needed by the temple and hall. Keep Heracles close enough to intercept returning beasts. |
| [The Broken League](../adventures/league.json) | 12 | Hard | Guard the shore before sending an army overseas. Fleece helps ordinary homes supply archers. Wine and arms bring hoplites to estates. |
| [The Sunken Kingdom](../adventures/sunken.json) | 12 | Expert | Keep the harbour open to the sea and protect the wharves. Decide whether the capital needs cash or a temporary increase in production. |
| [The Measure of the Nile](../adventures/nile.json) | 5 | Moderate | Store the first harvest and spend the levy on irrigated basins before high water. |
| [The Six Steps](../adventures/steps.json) | 4 | Challenging | Reserve a five-by-five site on the plateau and connect the limestone quarry to a storehouse. |
| [A Thousand Lamps](../adventures/lanterns.json) | 4 | Hard | Expand sesame farming beyond household demand to reserve oil for the procession. |

## Crossing a river

Select **Road** and drag from clear land on one bank to clear land on the
other. The gold section previews a timber bridge. Review the total and
confirm. Each new water tile costs four times the ordinary road rate.
A bridge needs two banks and a straight span. Place junctions, bends and
roadblocks on dry land. Walkers can cross the deck and ships keep their
water route. Clearing a plank or its approach takes out the whole span.

Existing saves keep their original terrain. New towns use open channels
where the old maps had fixed crossings.

## Growing beyond the first district

The former 64 × 64 capitals now cover 128 × 128 tiles. The two maritime
capitals retain their 112 × 112 harbours and separate island maps.
Existing towns keep the map, objectives and construction rules in their saves.
Start a new town to use the expanded layout.

A loop with sixteen fully developed houses holds 704 residents. Two such
loops hold 1,408. The following finales require a third district or a denser
layout. Each housing goal counts people living at the specified grade or
better. Empty houses contribute nothing. Hold all goals for four consecutive
months. Plan additional markets, water, service routes and local food storage.

| Campaign | Total population | Residents at grade | Minimum grade |
| --- | ---: | ---: | --- |
| The Six Steps | 1,700 | 1,220 | Scribe’s villa |
| The Measure of the Nile | 1,460 | 960 | Festival villa |
| The Long Table | 1,550 | 1,000 | Festival house |
| A Thousand Lamps | 1,600 | 1,080 | Festival villa |

A working building must be finished, connected, undamaged, open and fully
staffed. Production goals count goods made locally since the chapter began.
Imports, gifts and stock carried over from a previous chapter contribute
nothing. Goods still count after being consumed or shipped.

## Egyptian monuments

Place quarries on pale limestone outcrops. A small deposit south of the
starting village supports early work. A larger deposit across the river
rewards a bridge and local storage. Connect the quarry, a storehouse and the
construction site by road. Haulers carry up to 20 units per trip. Each third
of the supplies unlocks another phase of work. Foundations, masonry and
finishing each take one third of the full construction time.

| Monument | Footprint | Supplies | Full crew | Days at full staffing |
| --- | --- | --- | ---: | ---: |
| Sun obelisk | 2 × 2 | 60 limestone | 30 | 90 |
| Step pyramid | 5 × 5 | 180 limestone and 80 grain | 180 | 240 |
| River sanctuary | 4 × 4 | 120 limestone, 40 linen and 30 oil | 80 | 150 |

Greek temples employ 60 builders for 120 days and heroes’ halls employ
40 for 60 days. Crews draw wages and return to the workforce on completion.
Egyptian sites start at low staffing priority. Inspect a site to check
staffing and deliveries, or change labour priority. Half a crew takes twice
as long. A broken road, a disaster or a missing crew stops work. Only a
finished monument counts toward objectives and improves nearby appeal.
Studio creators can set construction days to zero to finish on delivery.

Both new campaigns unlock monuments as their stories progress. The final
episode of The Measure of the Nile also unlocks all three for optional building.
Use `cargo test -p app --lib -- monument_campaigns pyramid_deliveries` to
exercise the new campaigns and reload a partially supplied pyramid.

## Egypt · The Measure of the Nile

The year begins with Shemu, the harvest. Emmer fields yield 170% in months 1–4.
During Akhet, months 5–8, high water cuts them to 40%. Peret brings normal
production in months 9–12. The cycle repeats. Irrigated basins yield 100%
throughout the year and need two extra workers each. Both use green floodplain.
The flood affects production without changing roads or flooding homes.

Supply linen from flax yards, then grow sesame on the gravel south of the
village and press it for oil. Reserve space along a housing loop for the
festival temple, scribal school and wrestling court.

Run `cargo test -p app --lib nile_` to check seasonal output and play all
five chapters on Standard with save and reload at every chapter boundary.

## Two journeys in The Sunken Kingdom

On the first voyage, Amber Reef brings home 1,500 drachmas and Tern Haven increases salt output by 80% for 18 months. Settle 360 people and hold the objectives for three months within 22 months.

On the second, Bell Rock brings home 3,000 drachmas and Lantern Key increases fish production by 80% for 24 months. Settle 480 people and hold the objectives for four months within 20 months. The capital waits during each expedition. Both choices remain available on the second journey.

## Checking a campaign

Run `cargo test -p app --lib new_campaigns_can_be_won -- --nocapture` for the five new stories on Standard. The test saves and reloads the town at each episode boundary, plays all four island combinations, and requires victory back in the capital. It rejects episodes that finish in a single day. The builder knows the map and places orders immediately, so its times are a check on feasibility. Player pacing will vary.

The adventures reuse the starting districts of The Black Sails, The Lion of the Hills and The Salt Kings, with changes to the surrounding terrain. Each JSON file can be opened independently in Studio. The campaign paintings and shared island chart are built into the game and Studio.
