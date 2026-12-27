# Campaign library

Open **Campaigns & adventures** from the title screen or **Games** from a town.
Select **Greece** or **Egypt** to browse that civilization. **All** restores the
full list, including open play and challenges. Opening a campaign shows its
chapters. Back returns to the same selection.

In Studio, set **Civilization** on the adventure that begins a campaign.
Campaigns with the same label share a button. An empty label appears under
**Other** when there are multiple groups.

The eleven campaigns contain 98 episodes. Choose any campaign directly from the adventures list. Each keeps its own progress. The challenge on a campaign card describes the story. The difficulty you choose when starting a city still applies.

| Campaign | Episodes | Challenge | First decision |
| --- | ---: | --- | --- |
| [Children of the Forge](../adventures/forge.json) | 10 | Moderate | Place the smithy close to the copper mine. Decide how much of its output to sell to Chalkis once your estates need arms. |
| [The Oracle’s Warning](../adventures/oracle.json) | 8 | Moderate | Stock grain before making offerings. The ash cuts wheat production for eight months. Keep the reserve, population and favour targets together for five months within the deadline. |
| [The Labours of the Crown](../adventures/labours.json) | 10 | Challenging | Trade fleece for the marble needed by the temple and hall. Keep Heracles close enough to intercept returning beasts. |
| [The Broken League](../adventures/league.json) | 13 | Hard | Guard the shore before sending an army overseas. Fleece helps ordinary homes supply archers. Wine and arms bring hoplites to estates. |
| [The Sunken Kingdom](../adventures/sunken.json) | 12 | Expert | Keep the harbour open to the sea and protect the wharves. Decide whether the capital needs cash or a temporary increase in production. |
| [The Measure of the Nile](../adventures/nile.json) | 5 | Moderate | Store the first harvest and spend the levy on irrigated basins before high water. |
| [The Six Steps](../adventures/steps.json) | 4 | Challenging | Reserve a five-by-five site on the plateau and connect the limestone quarry to a storehouse. |
| [A Thousand Lamps](../adventures/lanterns.json) | 5 | Hard | Expand sesame farming beyond household demand to reserve oil for the procession. |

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

## Five additional episodes

Each additional episode has its own briefing, hints and optional distinction.
Start a fresh adventure to play the new sequence. Existing towns use their
saved version of the story.

### Children of the Forge · Two Ledgers

After The Guild Seal, open Doros for 350 dr. Sell wine there and arms to
Chalkis. Keep a winery near the trading post for export and another near
local storage for the estates. For three months maintain 12 hoplites, a fully
staffed trading post and chapter surpluses of 880 dr with Chalkis and 360 dr
with Doros. Keep 10,500 dr for mastery. In The Last Apprentices the guild must
also forge 180 fresh arms, even if earlier exports covered its sales quota.

### The Broken League · The Grain Escort

Before the siege, defend the bay against 18 raiders and six corsairs on
Standard. Give towers first choice of workers. A victory delivers up to
220 food and improves relations with Chalkis by ten. Keep both towers fully
staffed, 12 hoplites and 24 archers for three months. If the convoy falls,
another attempt arrives every seven months. Keep 5,000 dr for mastery.

### The Common Crown · A Chorus in Two Voices

The Long Table opens the gymnasium, academy and stadium before the river games.
Keep two theatres fully staffed, reach 930 residents with culture and 820
with education, and house 700 people at Scholars’ house level or better.
Hold for three months. Reach 1,050 residents with athletics for mastery.

### The Salt Kings · The Olive Anchorage

Found [Ione](salt-kings.md) and receive three oil shipments. A ship only counts
if it unloads goods. Leave harbour space and keep a full crew on the docks.

### A Thousand Lamps · The Last Canal

After the twin beacons, the city loses up to 150 food and ordinary fields
yield half their normal harvest for six months. Staff three irrigated basins,
maintain 900 residents and produce 7,200 food and 360 oil locally. Hold for
three months within a 36-month deadline on Standard. Save 500 food for mastery.

## Egypt · The Measure of the Nile

The year begins with Shemu, the harvest. Emmer fields yield 170% in months 1–4.
During Akhet, months 5–8, high water cuts them to 40%. Peret brings normal
production in months 9–12. The cycle repeats. Irrigated basins yield 100%
throughout the year and need two extra workers each. Both use green floodplain.
The flood affects production without changing roads or flooding homes.

Supply linen from flax yards, then grow sesame on the gravel south of the
village and press it for oil. Reserve space along a housing loop for the
festival temple, scribal school and wrestling court. The last procession
needs 1,300 residents with a current temple festival visit, including any
lower-grade homes reached by the walker. It also needs 960 residents in
Festival villas. Check the route when coverage expires even with both
temples fully staffed. Hold the goals for four months.

Run `cargo test -p app --lib nile_` to check seasonal output and play all
five chapters on Standard with save and reload at every chapter boundary.

## The Broken League · The Evacuation

Intercept the raiders on the southern shore while the ferries from Chalkis
cross. The earlier landing does not count. A successful defence improves
standing with Chalkis by ten. Keep its route open and maintain at least
12 hoplites and 12 archers for three months. Leave wine and weapons for
the estates and keep fleece deliveries moving in the ordinary district.

## The Sunken Kingdom · Island supplies

Both voyages need three fully staffed fishing wharves and a granary.
The capital waits during each expedition. Cargo goes into available storage
on return, so leave granary space before setting out.

| Voyage | Residents | Food in stores | Hold | Standard deadline | Additional reward by landing |
| --- | ---: | ---: | --- | --- | --- |
| The First Sounding | 360 | 120 | 3 months | 22 months | Amber Reef pays 1,500 dr. Tern Haven raises salt output 80% for 18 months. |
| The Drowned Bells | 480 | 200 | 1 month | 26 months | Bell Rock pays 3,000 dr. Lantern Key raises fishing output 80% for 24 months. |

### The Long Swell

The storm costs up to 100 stored food, halves fishing output for six months
and interrupts both salt routes until the chapter ends. Lantern Key's
bonus combines with the storm for 90% of normal output while both apply.
Produce 5,400 food locally, earn 540 dr from Lyra, and keep 1,750 people
and 18,000 dr. Hold all goals for six months. A reserve of 500 food on
the last day earns the distinction. Both salt routes reopen for The False Beacon.

### The Raised Road

After paying 6,000 dr for the causeway, rebuild the treasury to 30,000 dr
and fully staff a harbour. Earn a trade surplus of 660 dr with Aster, 540
with Lyra and 320 with Nisi. Hold all five goals for five months.
Supply both salt buyers while reserving enough salt for Lyra's cured fish.

## Studio objectives

**Deliveries received** counts successful visits from the chosen city during
the chapter. A visit unloading several goods counts once. Visits that only
buy exports and ships that find no room do not count.

**Trade surplus** measures sales less purchases for a single city since
the chapter began. Route fees, taxes and rewards do not affect the counter.
**Residents served** counts occupants while their last service visit is
current. Choose a service and a population target. Both goals support
chapter holds, hints and mastery.

## Checking a campaign

Run `cargo test -p app --lib -- objective_routes --ignored --nocapture`
to play the five expanded stories, The Measure of the Nile and The Sunken
Kingdom on Standard and Hard. Both island choices in The Salt Kings and all
four combinations in The Sunken Kingdom are included. This builder has
a 216-month test limit. In-game expedition deadlines still apply.

Run `cargo test -p app --lib new_campaigns_can_be_won -- --nocapture` for the five new stories on Standard. The test saves and reloads the town at each episode boundary, plays all four island combinations, and requires victory back in the capital. It rejects episodes that finish in a single day. The builder knows the map and places orders immediately, so its times are a check on feasibility. Player pacing will vary.

The adventures reuse the starting districts of The Black Sails, The Lion of the Hills and The Salt Kings, with changes to the surrounding terrain. Each JSON file can be opened independently in Studio. The campaign paintings and shared island chart are built into the game and Studio.
