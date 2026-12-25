# Campaign library

The eight campaigns contain 80 episodes. Bread, Wine and Bronze, The Common Crown and The Salt Kings account for the original 29. Choose any of the five new campaigns directly from the adventures list. Each keeps its own progress. The challenge on a campaign card describes the story. The difficulty you choose when starting a city still applies.

| Campaign | Episodes | Challenge | First decision |
| --- | ---: | --- | --- |
| [Children of the Forge](../adventures/forge.json) | 9 | Moderate | Place the smithy close to the copper mine. Decide how much of its output to sell to Chalkis once your estates need arms. |
| [The Oracle’s Warning](../adventures/oracle.json) | 8 | Moderate | Stock grain before making offerings. The ash cuts wheat production for eight months. Keep the reserve, population and favour targets together for five months within the deadline. |
| [The Labours of the Crown](../adventures/labours.json) | 10 | Challenging | Trade fleece for the marble needed by the temple and hall. Keep Heracles close enough to intercept returning beasts. |
| [The Broken League](../adventures/league.json) | 12 | Hard | Guard the shore before sending an army overseas. Fleece helps ordinary homes supply archers. Wine and arms bring hoplites to estates. |
| [The Sunken Kingdom](../adventures/sunken.json) | 12 | Expert | Keep the harbour open to the sea and protect the wharves. Decide whether the capital needs cash or a temporary increase in production. |

## Two journeys in The Sunken Kingdom

On the first voyage, Amber Reef brings home 1,500 drachmas and Tern Haven increases salt output by 80% for 18 months. Settle 360 people and hold the objectives for three months within 22 months.

On the second, Bell Rock brings home 3,000 drachmas and Lantern Key increases fish production by 80% for 24 months. Settle 480 people and hold the objectives for four months within 20 months. The capital waits during each expedition. Both choices remain available on the second journey.

## Checking a campaign

Run `cargo test -p app --lib new_campaigns_can_be_won -- --nocapture` for the five new stories on Standard. The test saves and reloads the town at each episode boundary, plays all four island combinations, and requires victory back in the capital. It rejects episodes that finish in a single day. The builder knows the map and places orders immediately, so its times are a check on feasibility. Player pacing will vary.

The adventures reuse the starting districts of The Black Sails, The Lion of the Hills and The Salt Kings, with changes to the surrounding terrain. Each JSON file can be opened independently in Studio. The campaign paintings and shared island chart are built into the game and Studio.
