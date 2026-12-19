# Marvel Rivals template

Copies the presence Marvel Rivals sends itself. Code: `src/marvel.rs`.

## What the game sends

The game sets its presence through Discord's Social SDK (`discord_partner_sdk.dll`), wrapped by NetEase's `NtUniSdkDiscordSlayer.dll`. The wrapper's fields are `details`, `state`, `largeImageKey/Text/Url`, `smallImageKey/Text/Url`, `partyId`, `partyCurrentSize`, `partyMaxSize`, `partyPrivacy`, a join secret and start/end timestamps. The text itself comes from the game's scripts (`script.uep`), which are encrypted, so the strings below come from cards seen on Discord.

- **Application:** `1314395942253756416` (`CLIENT_ID`), Discord's own entry for the game, named "Marvel Rivals". It has no uploaded images; the large image is the app icon.
- **Details:** always `Super Hero TPS 6v6`.
- **State:** `Idle` alone, with no party. `In Team` in a team, with the party size out of 6 (Discord shows "In Team (1 of 6)") and a join secret, which makes Discord show **Ask to Join**.
- **Timer:** counts from when the state began.
- **Small image:** a hero portrait with hover text; its source is unknown, so the profile takes a URL (`Settings::small_image`).

Discord adds the rest itself:
- **Get on Steam:** comes from the app's Steam listing.
- **Streak, Trending and Marathon badges:** Discord computes these per application.

The "Connect Account" button and the season rank line come from a linked game account, which a local program can't set.

## The simulation

A session starts Idle, joins teams of `team_min` to `team_max`, sometimes changes size or goes back to Idle, and ends when the game closes. The presence clears until the next session, unless `Settings::breaks` is off. Team size 1 to 1 stays Idle. After a gap longer than `MAX_CATCH_UP` (the PC slept), the session restarts.
