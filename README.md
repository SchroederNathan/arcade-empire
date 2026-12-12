# Arcade Empire

![Arcade Empire](docs/hero.png)

Arcade Empire is an isometric pixel-art tycoon game built on [Exact](https://github.com/expo/exact). You start with an empty 6 by 6 room on a 48 by 48 expandable plot, buy arcade machines, divide rooms with rotatable interior walls, and guests walk in from the street to play them. Their money pays for more machines, more land, staff, and upgrades.

The world is Rust in `logic/`. The HUD and pixel-art title screen are Contract in `app.contract`. The same source builds for the web, iOS, Android, and macOS. The current automated gameplay and HUD checks cover Rust and web. See Known limits for native coverage.

## Growing your arcade

- **Start earning.** A Retro Cabinet costs $200. Put three together for Retro Row. If you cannot afford a cabinet and have no attractions, the Shop offers a free Retro loaner. Its base resale value is zero. If you have lost the floor, lay two free Purple Checker tiles side by side on owned land and leave one tile open for the player.
- **Compare machines.** Select a machine for sales, profit, occupied capacity and waiting guests over the last minute. Machines stay open without intervention. Machine net deducts accrued upkeep. The hourly HUD also includes staff costs. Upgrades raise upkeep with the machine’s speed and payout. The upgrade button shows the new per-minute cost and estimated net earnings at 50% utilization. Changing a price or activating a boost never changes upkeep. Manage → Overview shows guest feedback, queue pressure and the profit map.
- **Design a room.** Placement and move previews show changes to combos. Manage → Combos lists the recipe and radius for each discovery. Two Mastery contracts reward 15 and 120 paid plays on machines in active combos. A play counts once even if the machine belongs to several combos. Spend Golden Tokens on permanent looks under Manage → Themes. Each needs a level and a discovered combo. Put matching decor directly beside the right game for its bonus. You can change owned themes for free.
- **Book a show.** Open Manage → District Tour at level 2. Spotlight attracts fans of the featured collection and scores two points per matching paid play. House scores one per paid game anywhere in this venue. Each route has a different bonus. Switch at any time and keep both scores. Claim either route once to move on.
- **Build for the festival.** Each district has 19 shows. The last seven open at level 25. Three festival shows ask for a live combo on House. Tap the recipe to shop for the missing pieces, or play Spotlight with a smaller layout. A sold or moved combo stops scoring until it is back together. Your points stay banked.
- **Earn the Empire Crown.** Each district finale adds a trophy outside your arcades and a permanent benefit across the chain. Tap the trophy count for your progress across all 114 shows. Complete all six districts to win the crown. You can keep building and entering cups afterward.
- **Enter a cup.** Starting at level 5, open the seasonal tournament in Manage or on the Contracts Board. Beat the simulated rival in three minutes of active play at that branch. Each paid play on a featured game scores one point, or two in a combo. Collect the prize or advance after a loss to change seasons. The City, Regional, National and World Cups open at levels 11, 15, 20 and 25.
- **Open another venue.** At level 10 with $150,000 lifetime earnings and at least one unclaimed star, choose Boardwalk or Downtown under Manage → Branch. Arena, Skyline and Grand Central open at levels 14, 18 and 21. Each location keeps its floor, cash, staff, contracts, trophies and chosen look. Stars, Golden Tokens, owned themes, discoveries and boosts travel with you. Visit an existing location for free to collect its passive earnings. The first four stars each add 15% to pay. The combined bonus approaches 120% as your chain grows.
- **Reuse a layout.** Build → Blueprint saves one layout for the whole career. Open it at the destination to see the cost of new land, finishes and items. Matching items keep their levels, prices and sales history. Extra land stays yours. A plan that would remove items is refused. Confirm to build, then use Undo to reverse the purchase in one step.
- **Try a test world.** The Start Menu and Manage offer sample arcades. Changes in a sample, including its branches, themes and blueprint, disappear when you leave. Manage → Overview → Festival starts at the final Old Town show with all six late-game cabinets. Choose Exit test or Return to my arcade to resume the career.

### New cabinets

Each fits on a single tile. These combinations work with the corresponding theme equipped.

| Level | Cabinet | Price | Theme and adjacent decor |
| --- | --- | --- | --- |
| 12 | Prism Drop | $58,000 | Retro Paradise with a palm or fern |
| 14 | Pearl Diver | $66,000 | Plush Kingdom with a plush shelf or statue |
| 16 | Vinyl Rush | $76,000 | Rhythm Club with a lava lamp |
| 19 | Turbo Rally | $88,000 | Sports Zone with an arcade sign |
| 22 | Orbit Pinball | $100,000 | Luxury Arcade with a robot statue |
| 25 | Citylight Encore | $115,000 | Rhythm Club with a lava lamp |

## Run the game

Install Bun 1.4.2 and Rust. The game expects an Exact checkout at `../expo/exact-arcade-empire`, at the commit in `EXACT2_COMMIT`. Set `EXACT` to use another path.

```sh
git clone https://github.com/expo/exact ../expo/exact-arcade-empire
git -C ../expo/exact-arcade-empire checkout "$(cat EXACT2_COMMIT)"
bun ../expo/exact-arcade-empire/scripts/exact.mjs setup
```

| Target | Command |
| --- | --- |
| Web | `bun exact.mjs web` |
| macOS | `bun exact.mjs mac --run` |
| iOS simulator | `bun exact.mjs ios --run --sim <udid>` |
| Android | `bun exact.mjs android --run` |
| Windows | `bun exact.mjs windows --run` |

Boot an iOS simulator with SimSlim before you run the game on it: `simslim-agent-boot <udid>`.

Start an Android emulator with `-gpu swiftshader_indirect`. With `-gpu host` on an Apple silicon Mac, the renderer got no GPU device and the game stayed on its loading cover.

## Check your change

```sh
bun run check
```

`bun run check` runs these steps in order and stops at the first failure.

1. `tools/check-exact.mjs` compares the Exact checkout with `EXACT2_COMMIT`.
2. `tools/sprites/glow.mjs --check` checks `art/textures/glow.png`.
3. `tools/sprites/pack.mjs --check` compares `art/atlas.png`, `art/atlas2.png`, and `atlas.json` with `art-src/`.
4. `tools/sprites/ui-icons.mjs --check` checks the UI icons and shop thumbnails in `assets/ui/` and `assets/thumbs/`.
5. `bun test tools/` tests the sprite and release tools.
6. `bun exact.mjs test-rust` runs the hostless Rust tests in `logic/tests/` and the determinism lints.
7. `bun exact.mjs test web` builds the web game and runs `app.test.contract` in a browser.

To run the HUD tests on another host, use `bun exact.mjs test ios --sim <udid>`, `bun exact.mjs test macos`, or `bun exact.mjs test android`.

### Measure the career

The District Tour targets about 20 hours of active play from an empty arcade to the Empire Crown. An inactive venue earns cash but cannot score shows. Cups are optional. The timing estimate uses simulations at 60 Hz. Real players can spend more time designing, use blueprints to build faster, or visit branches in a different order.

After `bun exact.mjs test-rust`, run one full career with the command below. This long test is opt-in. It uses the regular construction, management and travel commands, checks every finale and prints the time per show. The `average` bot makes decisions every 15 seconds. The `optimal` bot acts every second. Both use recent sales to choose a route.

```sh
cd .shells
TOUR_STYLE=average TOUR_SEED=11 cargo test -p arcade-empire-logic --locked --test economy full_career_pacing -- --ignored --nocapture
```

## Send a build to TestFlight

```sh
bun run testflight
```

`bun run testflight` runs `eas build --platform ios --profile production --auto-submit` in `release/`. An EAS macOS worker clones Exact at `EXACT2_COMMIT`, builds the game, and signs the `.ipa` with the credentials that EAS holds. EAS Submit then uploads the `.ipa` to App Store Connect. EAS increments the build number. The version comes from `release/app.json`.

`bash tools/testflight.sh --check` tells you what is missing, and starts no build.

| File | Purpose |
| --- | --- |
| `release/app.json` | The Expo config that EAS reads: name, bundle id, version, EAS project id |
| `release/eas.json` | The build profiles and the App Store Connect app id |
| `release/.eas/build/*.yml` | The steps that an EAS worker runs |
| `.ci/prepare-ios.sh` | Installs Exact, Rust, and the Hermes bundles on the worker |
| `.ci/sign-ios.sh` | Imports the EAS certificate and profile into a temporary keychain |
| `.ci/build-ios.sh` | Runs `bun exact.mjs ios --device --archive` |
| `.easignore` | The files that an EAS upload leaves out |

Exact's `app.json` and `release/app.json` must name the same bundle id and app name. `tools/release.test.mjs` fails when they do not agree.

### One-time setup

This setup is done for bundle id `com.schroedernathan.arcadeempire` on Apple team `PH3XBLZS8A`. EAS holds the distribution certificate, the App Store provisioning profile, and the App Store Connect API key. `release/eas.json` holds the App Store Connect app id.

Do these steps again only for a new bundle id or a new Apple team. They need an Apple account, so EAS asks questions in the terminal.

1. Run `bun install` in `release/`.
2. Run `eas credentials:configure-build -p ios -e production` in `release/`. EAS registers the bundle id and makes the App Store provisioning profile.
3. Run `eas build -p ios --profile production` in `release/`.
4. Run `eas submit -p ios --latest` in `release/`. EAS creates the app in App Store Connect and connects an App Store Connect API key.
5. Write the "ASC App ID" that EAS prints to `submit.production.ios.ascAppId` in `release/eas.json`.

### See the builds in TestFlight

```sh
cd release && eas submit:status -p ios
```

Apple processes each upload before testers can install it. Add testers in App Store Connect.

### Check the packaging without Apple credentials

```sh
cd release && eas build --platform ios --profile unsigned
```

This build has an ad hoc signature. It shows that the worker can build the game, and it cannot go to TestFlight. On this Mac, `bun exact.mjs ios --device --archive out.ipa --unsigned` does the same.

## Add an item

A new machine needs sprites and one table row. It needs no Rust and no Contract change.

1. Draw the sprites and save them under `art-src/<folder>/<item>/`. Name each file `<animation>.<rotation>.<frame>.png`, for example `idle.0.0.png` and `active.3.1.png`. Rotation 0 faces the lower left of the screen, and each next rotation is one quarter turn clockwise seen from above.
2. Run `bun tools/sprites/pack.mjs`. The packer refuses a sprite that breaks the art standard, and says why.
3. Add a row to `items.json`.
4. Run `bun run check`. A test runs `Catalog::problems` on the tables, so a row with a missing frame, a wrong sprite width, or an interaction tile inside the footprint fails with the item's id and the reason.

The shop, placement, the customers, the economy, and the renderer all read the same row.

### The art standard

| Property | Value |
| --- | --- |
| Projection | 2:1 isometric |
| Tile | 64 by 32 pixels |
| Object sprite width | 32 pixels for each tile of footprint width plus depth |
| Anchor | The south corner of the footprint, on the bottom edge of the image |
| Person sprite | 16 by 30 pixels, feet on the bottom row |
| Background | Transparent |
| Light | From the top left |
| Filtering | Nearest neighbour |

`bun run sprites` regenerates all 1,068 pixel sprites, the radial glow texture, both 2048 by 2048 atlas pages with per-row silhouette hit spans, and the UI icons and thumbnails. Custom hand-drawn art replaces files in `art-src/` one for one.

## Change the balance

| File | Holds |
| --- | --- |
| `items.json` | Items, floor styles, wall styles, tags, ticket payouts, and glow colors |
| `perks.json` | Staff and upgrades |
| `combos.json` | Adjacency combo recipes and codex bonuses |
| `tuning.json` | Cash, land prices, machine upgrades, customers, experience, and offline earnings (hype/Fever, 3-lane Contracts, and Franchise rules live in `logic/src/`) |
| `atlas.json` | Two-page sprite rectangles and per-row silhouette hit spans. `pack.mjs` writes this file. |

The web dev loop applies a table edit to the running game without a rebuild.

## Move the Exact pin

```sh
git -C ../expo/exact-arcade-empire fetch origin main
git -C ../expo/exact-arcade-empire checkout origin/main
bun run exact:pin
```

`bun run exact:pin` writes the new commit to `EXACT2_COMMIT`, updates the generated files, and runs `bun run check`. Commit the result.

## Repository layout

| Path | Holds |
| --- | --- |
| `logic/src/grid.rs`, `plot.rs`, `objects.rs` | Tiles, rotations, floor, walls, doors, placed items |
| `logic/src/build.rs`, `manage.rs` | Construction commands with undo, and management orders |
| `logic/src/ledger.rs`, `hype.rs`, `combos.rs`, `franchise.rs` | Cash and Golden Token ledger, Hype and Fever Rush, adjacency combos, Franchise prestige |
| `logic/src/crowd.rs`, `staff.rs`, `sim.rs`, `path.rs`, `goals.rs` | Customers, visible walking staff, street walks, simulation tick, A* paths, 3-lane Contract Board |
| `logic/src/empire.rs`, `blueprint.rs` | District specialties, branch visits, layout pricing and construction |
| `logic/src/themes.rs`, `league.rs`, `insights.rs` | Permanent themes, seasonal competition, recent machine and guest activity |
| `logic/src/tour.rs` | Shows, collections, festival requirements, scoring and district rewards |
| `logic/src/save.rs` | Compact versioned saves (v1 through v9) and offline earnings |
| `logic/src/iso.rs`, `pick.rs`, `view.rs`, `gesture.rs` | Projection, sprite-silhouette picking, camera, taps, long-press carries, drags, and pinches |
| `logic/src/scene.rs`, `hud.rs`, `lib.rs` | Diffed sprites, interior wall cutaways, moving street traffic, bloom light pools, particles, chiptune audio, the HUD record, and the game tick |
| `logic/tests/` | Hostless tests for each module, 60-minute bot economy pacing, and the whole world |
| `app.contract`, `app.test.contract` | The pixel-art title screen, 8-bit HUD, 3-lane Contracts Board, and its tests |
| `assets/brand/` | Title artwork and the [Jersey 10 display font](assets/brand/Jersey10-OFL.txt) under the SIL Open Font License |
| `tools/sprites/` | Procedural pixel-art generators, two-page atlas packer with hit spans, icon generator, and tests |
| `decisions.tsv` | The decisions made while the game was built, with evidence |

The rules modules do not use the engine's world. `lib.rs` and `scene.rs` connect them to it, so most tests run without a host.

## Saves

The HUD persists the active game, a separate record for each inactive district and the shared blueprint in separate strings. Branch travel saves the outgoing location and activates the destination immediately. During play, construction changes save after about a second and money or management changes save every ten seconds. The VIP countdown, tournament progress and loaner status persist. Customer paths, recent performance samples and undo history reset on load.

Offline and inactive branches earn 50% of their measured base net for up to eight hours before perk bonuses. The first completed minute starts the rate. A profitable minute weighs one third in the moving average. A loss stops passive earnings. Sales of earning machines and price changes clear the old rate. Fever and the two-minute double cash boost only increase active takings.

`logic/src/save.rs` reads versions 1 through 9, including legacy 24 by 24 plots. Version 9 records both show scores and the booking per venue, plus the shared district trophies. Earlier saves start each tour with the opening act and retain the existing business. Version 8 reopens all machines, refunds technician hires and Reinforced Parts upgrades once per venue, and converts partial repair contract progress into credit toward combo plays. Refunds do not increase lifetime earnings. The local payroll clock, partial receipts, costs and Fever state carry over from version 7. Pending jackpots pay their base amount once when a venue reopens. Saves from before multi-venue ownership restore the existing venue. Prior locations erased by older releases cannot be recovered. To change the format, add a new record type, a conversion and a test loading the previous format.

## Known limits

- Each location holds 48 by 48 tiles, up to 400 items, 180 interior walls and 32 doors. The full-plot test checks a 16,000-byte budget per JSON-quoted save against the host's 16,384-byte string limit.
- `pins.json` has no baseline. `bun proof.mjs web` passes its checks, and `bun exact.mjs prove` fails in the proof tooling before the game runs.
- Native iOS, Android and macOS builds were last checked before the idle tycoon changes. Windows and Linux are untested.
- No physical phone has run the game.
