# Discord

How the app talks to the Discord desktop client. Code: `src/discord/ipc.rs`, `src/engine.rs`.

## Connection

Discord listens on the named pipes `\\.\pipe\discord-ipc-0` to `-9`, one per running client. Each frame is `opcode: u32 LE, length: u32 LE, JSON`. The app sends a handshake (`{"v": 1, "client_id": ...}`), reads the `READY` reply (which names the signed-in account), then sends `SET_ACTIVITY` commands. Discord answers every command; an `ERROR` answer means it refused that activity, and the connection stays usable.

- **Account choice:** with two Discord clients running, each pipe belongs to one account. `settings.discord_user` holds the chosen account's id; `None` takes the first client that answers.
- **Clearing:** Discord clears the presence when the connection closes, so quitting the app clears it. `Command::Quit` also sends an empty activity first.
- **Health check:** every `HEALTH_CHECK` the engine checks the pipe with `PeekNamedPipe`; a broken pipe (Discord restarted) reconnects and sends the presence again.
- **Retries:** a failed connect waits `RETRY_MIN`, doubling up to `RETRY_MAX`.
- **Rate limit:** at most `RATE_LIMIT` updates per `RATE_WINDOW`. Updates that come faster wait for a slot, and only the newest state is sent.

## Application IDs and titles

Discord accepts any application ID from a local program; there is no ownership check. The bold title defaults to the application's name, but the activity's `name` field replaces it: tested on this setup, `"name": "Title Override Test"` showed as the card title under Tracker's application. So custom profiles share one built-in ID (`profile::DEFAULT_CLIENT_ID`) and set their own title.

Discord shows buttons to other people, not to the account showing the presence.

## Images

`large_image` and `small_image` take an `https://` URL, which Discord proxies (`mp:external/...`), or the key of an image uploaded to the application.
