# Save transfer: local export, transfer codes, cloud saves

Three ways to move a save, all in addition to the game's own
`game_save`/`game_load` (which still write the slots in the
persistent data directory exactly as before):

| Method | Where | Format |
|---|---|---|
| File export/import | everywhere | raw save bytes (v2 `MSV2`, runner MSAV, or legacy port) |
| Transfer code | everywhere | `MSAVX/1` text (see below) |
| Google Drive cloud | native + web | the raw bytes as one hidden Drive file |

## Slots (0.4.0)

Interactive shells manage **three independent local save slots** and
**three independent Google Drive cloud save slots** (modelled on
HunterStory's slot bank and compare-and-choose conflict flow), rendered
inside MonkeyStory's own `Dialoger` parchment UI:

- **Local slots:** `slot1.msav`, `slot2.msav`, `slot3.msav` in the
  persistent data directory (on web, the in-memory store mirrored to
  IndexedDB), with the active autosave slot persisted in
  `monkeystory-active-slot.txt`.
- **Legacy migration:** when all three local slots are empty on boot,
  the newest existing valid save file is copied into `slot1.msav`
  (original file untouched).
- **Title Screen `Load`:** clicking `Load` opens the 3-slot chooser
  with `Load` / `New Game` plus a `Settings / Cloud` button.
- **In-game `Settings` -> `Save Slots`:** offers per-slot `Save` and
  `Load` / `New` actions; in-game autosaves write directly to the
  active local slot.
- **Cloud slots:** Google Drive's hidden `appDataFolder` stores
  `monkeystory_cloud_slot_1.msav`, `monkeystory_cloud_slot_2.msav`,
  and `monkeystory_cloud_slot_3.msav`. If Cloud Slot 1 does not exist
  yet and a legacy `monkeystory.sav` is present, Cloud Slot 1 reads
  from it while keeping its write id unset so uploading creates the new
  slot file without mutating the legacy backup.
- **Compare-and-Choose:** importing a file, transfer code, or cloud
  save into an occupied local slot opens a side-by-side chooser showing
  name, job, level, mesos, EXP, and save dates (MSV2 extension id 2,
  with native file mtime / Drive `modifiedTime` fallback). A
  `LATEST SAVE` badge appears only when both timestamps are known and
  strictly unequal. The player must explicitly click **Keep Current**
  or **Use Incoming** (Esc and outside clicks are ignored).

The native data directory is `~/Library/Application Support/MonkeyStory`
(macOS), `%APPDATA%\MonkeyStory` (Windows), or
`~/.local/share/monkeystory` (Linux). Headless/parity runs leave
`world.active_save_slot = None` and never patch `Load` or inject
`settingsgg`, preserving the original single-filename behavior
byte-identically.

## Local export (file + code)

```sh
# copy a slot out (no game data needed; exits immediately)
monkeystory --export-save=<slot>:<path>
#   path ending in .msavx  -> a transfer-code text file
#   anything else          -> the raw save bytes

# put a file back into a slot (raw .msav or .msavx both accepted)
monkeystory --import-save=<path>:<slot>
```

In game, no terminal needed on native: nothing extra — the CLI above
is the local export. On **web**, the page toolbar offers *Export save*
(downloads the slot file), *Import save* (file picker; raw or code),
and *Transfer code* (copy/paste dialog). On **Android** the in-game
Settings panel's Export/Import save use the Storage Access Framework
(the user picks the file; no storage permission is requested — SAF
grants access to exactly the chosen file), Copy code puts the
transfer code on the clipboard, and Paste code opens the game's own
text prompt. Cloud up/down on mobile still say so in a dialog rather
than doing nothing silently.

## Transfer codes (`MSAVX/1`)

```
MSAVX/1
ZOXD362I AAAAA6G2 KWFLCDIA ...
```

Base32 (RFC 4648, grouped in 8s) over: CRC-32 of the plain save bytes,
the plain length, then zlib-deflate of the bytes. Decoding tolerates
case, whitespace and a missing header, and verifies the CRC before
accepting — a corrupted paste is rejected, never half-loaded. A typical
save is a few hundred characters. Anyone holding the code holds the
save; treat it like the file.

Implemented as `gmrt::save::{export_code, import_code, save_to_code,
code_to_save}` — the same code path serves the CLI, the web shell and
the tests (`crates/gmrt/tests/save_transfer.rs`).

## Google Drive cloud saves

Free, cross-platform, and invisible: the `drive.appdata` scope gives
the app its own hidden folder in the user's Drive (not shown in
Drive UI, not counted against quota prominently), holding one file,
`monkeystory.sav` — the newest slot's exact bytes. The same file is
used by every platform, so upload on desktop, download on web.

**Clients (already created in the project; wired into the builds):**

| Platform | Type | Client id |
|---|---|---|
| Web | Web application | `755447036134-8cnc7a82koptjutguo9l0qn91b5k8l6o.apps.googleusercontent.com` |
| Desktop | Desktop app | `755447036134-86is2u29amrcilsehdu24q3ivug5s28r.apps.googleusercontent.com` |
| iOS | iOS (bundle `com.servepeak.monkeystory`) | `755447036134-a90nrbbfdo01aerc1ch2e8po2t2sqdkk.apps.googleusercontent.com` |
| Android | Android (package `com.servepeak.monkeystory`) | `755447036134-b5b9gdlu5tivco1cfsfin23j6fo01tol.apps.googleusercontent.com` (SHA-1 below) |

Consent screen: External, app name `MonkeyStory`, scope
`https://www.googleapis.com/auth/drive.appdata`; add your Google
account as a test user while the app is unverified.

**Android SHA-1:** `25:D3:C9:38:5B:58:72:A7:E4:3A:E0:39:92:CC:18:F1:C5:3E:C4:F9`
(the `android/debug.keystore` this repo creates on first packaging;
alias `monkey`, store password `monkeypass`). If the keystore is ever
regenerated, both fingerprints change and every Android OAuth client
must be re-issued: `keytool -list -v -keystore android/debug.keystore
-storepass monkeypass -alias monkey`.

**How the ids reach the binaries:** web — baked as the default by
`web/build.sh` (`GOOGLE_CLIENT_ID=<id>` overrides at build time);
desktop — `drive.rs` defaults to the desktop client but a runtime
`MONKEYSTORY_GOOGLE_CLIENT_ID` always wins, and
`MONKEYSTORY_GOOGLE_CLIENT_SECRET` stays env-only (loopback PKCE
does not need it). iOS/Android Drive sign-in is *not yet wired* in
the mobile shells — the client ids above are ready for when it is;
today mobile uses file/code transfer.

Without a client id everything local still works; the web cloud
buttons stay disabled and native cloud ops exit with an explanatory
error.

**Use:**

- Native CLI: `monkeystory --cloud-upload` / `--cloud-download`
  (download overwrites the newest slot, or `cloud.msav` if none).
- Native in game: **F9** uploads, **F10** downloads (off-thread; a
  sign-in wait never freezes the game). Closing the sign-in tab is
  invisible to the loopback listener, so pressing F9/F10 again
  **cancels the waiting job and starts a fresh one** immediately
  instead of waiting out the 180 s deadline; progress and the result
  appear in the window title (stderr is invisible in the GUI build).
- Web: the toolbar's *Cloud ↑ / ↓ Cloud* buttons.

**Presentation resolution (shell state, not a save):** **F8** on
native (or `--resolution=1x|2x|dynamic` on the CLI) and the web
toolbar's *Resolution* button cycle 1x → 2x → Dynamic. The choice
persists outside the game save (native sidecar
`monkeystory-resolution.txt` in the persistent data dir; web
`localStorage` key `monkeystory-resolution`), so it never enters
an MSAV/transfer-code/cloud payload. Only the painted size
changes — the sim surface and mouse coordinates are untouched;
mobile always letterbox-fits the screen.

**Auth flows.** Web: Google Identity Services token client
(`drive.appdata` scope, popup). Native: installed-app flow — PKCE
(S256) with a loopback redirect on `127.0.0.1` (Google's desktop
rules), browser opened once; the refresh token is cached in
`drive_token.json` in the data directory so later ops are silent.
Revoke anytime at myaccount.google.com/permissions; deleting that
file signs the native build out.

All Drive code lives in `crates/monkeystory/src/drive.rs` (native)
and the GIS block in `web/index.html`; both move bytes verbatim via
`gmrt::save::{read_bytes_at, write_bytes_at, newest_slot}`.
