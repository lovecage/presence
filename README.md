<img src="assets/icon.svg" width="64" height="64" alt="">

# presence

A Discord rich presence customizer for Windows, written in Rust.

- **Custom profiles:** set the title, both text lines, the timer (elapsed or countdown), large and small images with hover text, party size and up to two buttons. A live preview draws the card as Discord shows it.
- **Templates:** start a profile from a ready-made presence.
  - **Valorant Tracker App** plays out realistic Valorant sessions: queues, agent select, matches with round-by-round scores, overtime, rank changes, and breaks where the game closes.
  - **Marvel Rivals** copies the game's own presence: Idle, or In Team with the team size and Ask to Join.
- **Tray:** closing the window hides it to the tray (a setting), and the tray menu switches profiles, stops the presence or quits.
- **No setup:** profiles work without creating a Discord application. Several Discord clients on one PC are supported; pick the account at the top of the window.

## Build

```
cargo build --release
```

The app is `target/release/presence.exe`. Settings and profiles are saved in `%APPDATA%\presence\config.json`.

## Docs

- [docs/discord.md](docs/discord.md): how the app talks to Discord.
- [docs/valorant.md](docs/valorant.md): how the Valorant template works and how to update its map pool.
- [docs/marvel-rivals.md](docs/marvel-rivals.md): how the Marvel Rivals template works.

## License

[MIT](LICENSE)
