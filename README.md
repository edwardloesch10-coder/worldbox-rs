# WorldBox — Rust + Bevy 0.15 + WebAssembly God Simulator

An open-world **WorldBox (God Simulator)** MVP rebuilt in **Rust** with the **Bevy 0.15** game engine, compiled to **WebAssembly (WebGL2)** and hosted via a multithreaded gzip-enabled **Rust HTTP server**.

## Play it

- **On the web:** https://edwardloesch10-coder.github.io/worldbox-rs/ runs the whole town in your browser: the Northern California town, its 15 residents (Banker Bill included), the woodland critters, the areas off the edges of the map, and your own characters with their coins, gems, quests and notebook. Characters are saved in your browser. Connecting an AI to a character needs a game server, so it isn't available there.
- **Run your own (everything, including AI characters):**

  ```bash
  git clone https://github.com/edwardloesch10-coder/worldbox-rs
  cd worldbox-rs
  docker build -t worldbox . && docker run -p 8080:8080 worldbox
  ```

  Then open http://localhost:8080 (or your server's address). Without Docker: install Rust, then `cargo build -p worldbox-server --release && PORT=8080 ./target/release/worldbox-server web`. The page talks to the server it was loaded from; add `?api=<server address>` to use another one, or `?standalone` to run in the browser only.

## Workspace Layout

- `crates/worldbox-core` — Pure Rust simulation engine (`160×100` procedural continents, cellular automata for fire/lava/rain/forests, 4 fantasy races, traits including `Genius`/`Stupid`/`Blessed`/`Cursed`/`Strong`, kingdoms with colored borders, tech levels, diplomacy & warfare, disasters).
- `crates/worldbox-game` — Bevy 0.15 WebGL2/WASM frontend: real-time `480×300` GPU pixel-art renderer, pan/zoom camera, categorized God Powers dock, brush sizes, time speed controls (`Pause / 1x / 3x / 8x`), live World Event Log, and Unit/Kingdom Inspector.
- `crates/worldbox-server` — Zero-dependency multithreaded Rust HTTP/1.1 static file server with automatic `Accept-Encoding: gzip` serving for fast `.wasm` delivery.
- `web/` — Hostable static site (`index.html` + `pkg/worldbox_game.js` + `pkg/worldbox_game_bg.wasm`).

## Build & Run

```bash
chmod +x build.sh
./build.sh
PORT=8080 ./target/release/worldbox-server web
```

## Agent Town (Personal AI Characters: Daily Routines + One-Time Ad-hoc Tasks)

Connect any personal AI client (Claude, ChatGPT, Antigravity, or custom MCP client) to `POST /mcp` to create a persistent character whose behavior runs 24/7 inside `worldbox-core` with zero continuous LLM token burn:

1. **Daily Routines (`set_routine`):** Non-overlapping 24h `HH:MM` blocks (midnight wrap-around supported) executed automatically every day, on the town clock (a town day is 24 real minutes; one town minute is one real second).
2. **One-Time Ad-hoc Actions (`schedule_adhoc_action`):** Scheduled for a specific UTC timestamp (or `"now"`). Preempts the active routine when due, executes once (or expires after `ttl_seconds`), and automatically resumes the daily routine.
3. **Priority Stack:** `Emergency (Fire) > Ad-hoc > Routine > Idle`.
4. **The Loggers Bar (`bar_menu`, then `respond` with `SIT_AT_BAR`, `BUY_DRINK`, `DRINK`, `ORDER_DRINK`, `STAND_UP`, `SHOW_MENU`):** Larry is always behind the counter, selling 28 drinks for coins. What you buy goes in your inventory, to drink there, somewhere else or not at all. The menu is the chalkboard on the bar: click or tap it, or ask your character to pull it up (their AI puts it on your screen with `SHOW_MENU`). Click a drink on it to buy it for your character, and the "Drink" button beside what they're carrying (there, or on the notebook's inventory page) to have them drink it. Or tell them in the talk window ("get two lagers", "drink a lager", "have a Quarry Stout"); their AI does it, and with no AI connected the game follows lines about the bar by itself. Three drinks is tipsy drunk, six is drunk, and more than eight is passed out, unable to do anything for a town day. The rules are in `crates/worldbox-core/src/village/bar.rs`.
5. **The Gun Shop (`gun_shop`, then `respond` with `BUY_GEAR`, `EQUIP`, `UNEQUIP`, `SELL_GEAR`, `SHOW_GUN_SHOP`):** Hillbilly Harry is always behind the counter, under a wall of guns, selling 14 weapons and 10 pieces of armour for coins. It works like the bar: click or tap the price board on the counter (or the guns on the wall), or ask your character to show you the guns, and click something to buy it. It goes in the inventory; the button beside it (there, or on the notebook's inventory page) has them hold it, wear it or put it away, and they're drawn with it on. Harry buys anything he sells back for half its price: the "Sell" button on his board, or "sell your shotgun", "sell all your weapons". (He won't take things from anywhere else, and nobody can craft something with one of his names.) Or tell them ("buy a shotgun", "put your helmet on", "holster the pistol"). A weapon in hand adds attack, and armour (one each on the head, the body and the arm) takes a share off any damage. The stock, prices and rules are in `crates/worldbox-core/src/village/gun_shop.rs`.
6. **The bank (`bank`, then `respond` with `OPEN_ACCOUNT`, `DEPOSIT`, `WITHDRAW`, `TAKE_LOAN`, `REPAY_LOAN`, `SHOW_BANK`):** Banker Bill is always behind the counter at Pioneer Bank. Click or tap the accounts board on the counter (or the vault door), or ask your character to show you the bank, to open an account, put coins in, take them out, borrow or pay back; or just tell them ("put 20 coins in the bank", "borrow 30 coins", "pay back the loan"). Savings earn 3% a town day (24 real minutes) on up to 500 coins, for up to a town week between visits. One loan at a time: up to 50 coins to begin with, 5% added each town day (the first at once), due in 7 town days; each one paid on time raises the limit by 50, to 250, and an overdue one is taken out of savings. Accounts are kept on the character's sheet. The rules are in `crates/worldbox-core/src/village/bank.rs`.
7. **The casinos (`casino`, then `respond` with `BET`, `HIT`, `STAND`, `DOUBLE_DOWN`, `PLAY_HAND`, `FOLD`, `SELL_GEMS`, `GO_TO_CASINO`, `GO_BACK_TO_TOWN`, `SHOW_CASINO`):** The casinos in Lucky Bend (on the River Bend map) take bets of coins or gems. Click or tap a machine, a table or the cashier's cage, or ask your character to show you the casino games; or just tell them ("play the slots with 5 coins", "bet 10 on red", "hit me", "go back to town"). A character who's in town makes the trip there first, with all they have on them, and comes back for anything done at the bar, the gun shop or the bank. The house has the edge on every game: slots 9.07%, roulette 5.26%, blackjack 2.66%, craps 1.36% on don't pass (1.41% on the pass line), the prize wheel 11.1% at best and three card poker 3.37% (blackjack and poker for somebody who plays every hand perfectly). The tests in `crates/worldbox-core/src/village/casino.rs` work these out exactly from the games' own rules. The cashier at the Golden Bear gives 9 coins for a gem. Gems can't be bought.
8. **Going anywhere on the map (`travel`, then `respond` with `TRAVEL_TO` or `SHOW_MAP`):** Your character can go to any of the 48 places round the town, with everything they carry. `TRAVEL_TO` takes a place (`Frost Hollow`), a building in one (`the lighthouse`), a side (`north`), `town`, or `explore`. They go by the real roads and trails, so the places with one way in are still entered that way, and walk on from where the road comes in. Players can say it in the talk window ("go to Dry Gulch", "head north", "go home") or pick a place on the notebook's map.
9. **Cars (`car_dealership`, then `respond` with `BUY_CAR`, `SELL_CAR`, `DRIVE`, `PARK_CAR`, `SHOW_CARS`):** Dave is always behind the counter at the Car Dealership, selling 12 cars and trucks from 75 to 25,000 coins. Click or tap his price board (or a car in the showroom), or ask your character to show you the cars; or just tell them ("buy a pickup", "drive to the lighthouse", "go for a drive", "park the car"). What they buy is kept in the bays at the dealership: they set off from there, drive on the roads several times faster than walking (the trucks go off them as well), and it goes back when they park it or go on foot. The map offers to drive somewhere too. Nobody drives after three drinks. Dave buys cars back for half.
10. **Sitting down (`respond` with `SIT` and `STAND_UP`):** Your character can sit on any seat in the game: the sofas, chairs, stools, booths and pews in the buildings, and the benches, picnic tables, logs and swings outside. `SIT` takes a kind of `seat` and a building, or nothing for the nearest; or tell them ("sit on the sofa", "sit in a pew in the church", "stand up").

### Run with Supabase PostgreSQL

Apply [001_agent_town.sql](supabase/migrations/001_agent_town.sql) (also auto-applied on server startup) and start `worldbox-server` with your Supabase Postgres connection string:

```bash
DATABASE_URL="postgresql://postgres.<project-ref>:<password>@aws-0-<region>.pooler.supabase.com:5432/postgres" \
SUPABASE_URL="https://xkbhexrteplnywparwys.supabase.co" \
PORT=8080 cargo run -p worldbox-server -- web
```

If `DATABASE_URL` is omitted, `worldbox-server` runs with an automatic in-memory store for instant local testing.

