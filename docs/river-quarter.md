# The River Quarter

Choose **Adventures → The Common Crown → The Long Table**. The second page of the opening shows this plan. To try it without goals, choose **First City: at your leisure**.

![River Quarter, sixteen houses around a rectangular road](../pictures/story/river-quarter.png)

## Build in stages

1. Draw a rectangle of roads measuring 20 tiles across and 7 down, counting the corners. Put a roadblock on the approach just west of the southwest corner. Carts, buyers and immigrants can pass. Local patrols stay on the 50-tile circuit.
2. Place eight 2×2 houses along each long outside edge. Begin with two wheat farms, a granary, a market, a fountain and a tax office. Add a fire station, architects’ office and infirmary. Keep space inside the loop for culture.
3. Expand to five wheat farms on meadow, two sheep pastures, two olive groves on stony ground, two presses, one storehouse and two markets in total. Keep the warehouses near the markets. Cover the supply roads with their own fire and inspection patrols.
4. Build the theatre, gymnasium and academy inside the loop as they unlock. Place the stadium beyond the east end. Check **Coverage** for gaps.

## Standard difficulty

The test town in free play uses ordinary construction orders. At month 48 it has 704 people, 281 available workers, 164 jobs and a monthly surplus of 158 dr. The remaining workers can staff industry or other districts. Across months 25–48 it stayed between 700 and 704 residents with no buildings lost. One home briefly fell to the Scholars’ tier. This example uses the built-in seed and does not establish a maximum for every map or difficulty.

Per 100 residents per month, budget 60 food, 10 fleece and 5 oil when all three are needed. At 704 people that averages 422.4 food, 70.4 fleece and 35.2 oil. Actual output varies with terrain, staffing, events and delivery time. A full Festival house pays 16 dr per month with tax coverage. A Great house pays 40 dr and supplies no workers. The guided introduction retains its teaching economy.

Run the example with `cargo run -p app -- --adventure adventures/first-city-free.json --demo 38400 --at goals --look 26,29 --zoom 0.95`. Print the monthly ledger with `GAME=2 cargo test -p app --lib the_books -- --ignored --nocapture`.

## Design references

The [Zeus Heaven block index](https://zeus.heavengames.com/misc/gameinfo/blocks) was unavailable to the research tool. An [Arqade discussion](https://gaming.stackexchange.com/questions/157667/how-do-i-adapt-this-housing-block-for-poseidon) links the compact common housing examples and discusses separating common and elite needs. The dimensions and budgets above come from this game's simulation.

The [Zeus manual, pages 16–17](https://www.andrewsteele.me.uk/technology/game_manuals/master_of_olympus_zeus.pdf#page=9) describes adventures made up of episodes with goals. In The Common Crown, each town carries over between episodes. The second adventure begins a fresh city. Studio calls the later episodes chapters.
