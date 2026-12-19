# Valorant Tracker template

Copies the presence of the Valorant Tracker Overwolf app (read from its v1.32.16 bundle) and drives it with a simulated Valorant session. Code: `src/valorant/`.

## What Tracker sends

Tracker uses application ID `1347234435434811525` (`TRACKER_CLIENT_ID`). Its five Discord options (`show_mode`, `show_party`, `show_score`, `show_rank`, `show_agent`) are all on by default; with all five off it clears the presence.

| Moment | `details` | `state` | Large image | Timer start |
|---|---|---|---|---|
| Game closed, Tracker open | `Reviewing Stats` | none | Tracker icon | session timer |
| Main menu | `In Main Menu` | `Party 1/5` | Tracker icon | session timer |
| Queue | `Swiftplay: In Queue` | `Party 1/5` | Tracker icon | session timer |
| Agent select | `Swiftplay: Agent Select` | `Party 1/5` | Tracker icon | session timer |
| Loading | `Swiftplay: Loading Screen` | `Hush \| Party 1/5` | Tracker icon | session timer |
| Round-based match | `Swiftplay: 3 - 1` | `Hush \| Party 1/5` | map art, map name on hover | match start |
| Deathmatch, TDM | `Deathmatch: 18 - 11` (kills - deaths) | `Hush \| Party 1/5` | map art | match start |

- **Session timer:** starts when Tracker opens (with the game) and restarts when a match ends. It keeps counting through queue, agent select and after the game closes.
- **Rank:** the small image is the rank icon with its name on hover, whenever the game is running. Rank 0 (Unrated) shows no badge, because Tracker's check treats id 0 as missing. With the rank option off, matches show the Tracker icon instead.
- **Button:** every update carries "Get Valorant Tracker" linking to `https://go.tracker.gg/valorant-ow-app-discord-presence`.
- **After the game closes:** Tracker keeps running in the background, so `Reviewing Stats` shows until Tracker or Overwolf is closed.
- With the agent option on and the party option off, Tracker's state keeps its trailing separator (`Hush | `); the template copies that.

## The simulation

`Sim` holds the current phase and when it ends, and `advance` steps through every phase change up to now. After a gap longer than `MAX_CATCH_UP` (the PC slept), the session restarts instead of replaying missed matches.

- **Session:** menu, queue, agent select, loading, match, back to the menu. A session plays a random number of matches, then the game closes for a break: `Reviewing Stats` for the whole break, as Tracker shows while it stays open in the background, then the game relaunches with the timer kept. The presence never clears on a break. `Settings::breaks` off keeps one endless session.
- **Lobby time** varies: mostly short, sometimes several minutes, occasionally long idle stretches.
- **Modes:** each queue picks a mode by `Settings::modes` weight. A party of four can't queue Competitive (`RANKED_BLOCKED_PARTY`), as in Valorant; with Competitive the only weighted mode, it plays Unrated instead. Rules per mode are in `data::MODES`: Competitive is first to 13 with overtime from 12-12 until a team leads by two; Unrated first to 13; Swiftplay first to 5; Spike Rush first to 4; Deathmatch first to 40 kills or `limit_secs`; Team Deathmatch to 100 team kills or `limit_secs`.
- **Rounds:** each match draws a team strength; each round is won with that chance plus a small momentum bonus or penalty from the last round. Round lengths come from `Mode::round_secs`.
- **Rank:** Competitive results move RR by the same range up or down, ranking up past 99 and down below 0. The moved rank is saved back to the profile.
- **Agent and party:** the agent is drawn from `Settings::agents` each match (empty means any); party size is re-rolled between matches within `party_min` and `party_max`.

The tests in `sim.rs` check the score rules, overtime, match lengths, Tracker's text format, breaks, rank movement and sleep recovery.

## Map pool and agents

`data/valorant.json` holds the Competitive rotation, the Team Deathmatch maps and the agent list. The app ships a copy (`data::BUNDLED_ROTATION`, `data::BUNDLED_AGENTS`), loads its cached copy at start, and refetches the file from `content::REMOTE_URL` when the cache is older than `REFRESH_AFTER`. A fetched file is used only when every list has entries.

**When Riot rotates maps or adds an agent,** edit `data/valorant.json` on `master` and push: running apps pick it up within `REFRESH_AFTER`. A new map needs its `image` URL; Tracker's art lives at `https://trackercdn.com/cdn/tracker.gg/valorant/db/maps/...` or `https://titles.trackercdn.com/valorant-api/maps/<uuid>/splash.png`. Also update the bundled lists in `data.rs` for the next release.
