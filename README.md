# SSBU Arena Anticheat

[![Mod downloads](https://img.shields.io/endpoint?style=for-the-badge&url=https%3A%2F%2Fraw.githubusercontent.com%2Fsbergeron42%2FSSBU-Arena-Anticheat%2Fdownload-badge%2Fdownloads.json)](https://github.com/sbergeron42/SSBU-Arena-Anticheat/releases)

Check **Team Attack** before joining an arena in **Super Smash Bros. Ultimate 13.0.5**. In the lobby, see the random-stage pool and each player's last received stage pick.

[Download v0.3.0 for Skyline](https://github.com/sbergeron42/SSBU-Arena-Anticheat/releases/download/v0.3.0/SSBU-Arena-Anticheat-v0.3.0.zip) · [Release notes and checksums](https://github.com/sbergeron42/SSBU-Arena-Anticheat/releases/tag/v0.3.0)

## Check Team Attack before joining

In **Battle Arenas → Join Arena → Public Arenas**, look below the arena type. Team Battle rows now show **Team Attack ON** or **Team Attack OFF**. Press **X** to refresh the list if a host recreates their arena.

| Team Attack ON | Team Attack OFF |
| --- | --- |
| ![Search result with Team Attack ON](screenshots/team-attack-on.png) | ![Search result with Team Attack OFF](screenshots/team-attack-off.png) |

Both screenshots show v0.3.0 running on a Switch. The new labels are in English. Opening a result still shows the usual **Team Battle** details. Other formats and unrecognized values keep their original captions. A plain Team Battle label does not tell you whether Team Attack is off.

## Read the stage card

**Lobby view · Two players, after a match**

The pool has seven of the eight expected stages. Hollow Bastion is faded and the card names it. Both players chose Green Greens.

![Arena lobby with the stage pool and two Green Greens picks at bottom right](screenshots/lobby.png)

**Large-room view · Hovering over a player**

When a player occupies a spot from 5 through 8, the card moves to the upper left. Point at a player to see their pick. This two-console test forced the large-room layout.

![Large-room layout with a Random pick bubble above a player](screenshots/hover.png)

The two lobby screenshots are from **v0.2.0** on hardware. In v0.2.1 the lower-right card starts 10 pixels farther down at 1080p and has 3 pixels less bottom padding. The upper-left card stays in place.

| Indicator | Meaning |
| --- | --- |
| Green | The random-stage pool matches all eight stages exactly. |
| Amber | At least one of the eight stages is missing. |
| Red | Extra stages are enabled. |
| Checking stages… | The plugin is waiting for a fresh reading. |
| Faded pick | The player is outside the ring. Their last selection may be out of date. |
| No pick yet | A selection has not arrived. This is different from choosing Random. |

The built-in list is Battlefield, Small Battlefield, Final Destination, Pokémon Stadium 2, Smashville, Town & City, Kalos Pokémon League and Hollow Bastion. **Legal** refers only to that list. The card does not verify tournament rules, detect every kind of cheating, or determine intent. In Choice arenas, a remote pick may only appear once both sides ready up. The card does not enforce settings, change picks or send extra network messages.

## Install or update

1. Start with a Switch running Atmosphère and Skyline for Ultimate 13.0.5. Close the game.
2. Download the release ZIP above and extract it to the SD card root. Merge the `atmosphere` folder with the existing one. Back up any older copy of this plugin before replacing it.
3. Confirm that there is one copy of `libssbu_arena_anticheat.nro` in `sd:/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/`.
4. Launch Ultimate and search for Team Battle arenas. The stage card appears once you enter a lobby. This version requires no ImGui add-on.

To uninstall, close the game and remove only that NRO. The plugin writes local diagnostics to `sd:/ultimate/arena-anticheat/`. The log and status files may include player names and stage choices. Review them before sharing. Unsupported versions or incompatible game code cause the plugin to skip installation of its hooks.

## Testing and limits

Two Switches took turns hosting password-protected public arenas and searching for them. Each guest saw the correct ON and OFF labels before joining, including after refreshing the list. A separate 1-on-1 search kept its original captions. All 25 host tests passed.

The two-player lobby spacing was checked on hardware in v0.2.1. Real three-to-eight-player lobbies and extended sessions still need testing. The search indicator reads the settings advertised by the host. It does not enforce them.

## Build from source

With Rust and cargo-skyline installed, run these commands from the repository root.

```sh
cd plugin
cargo skyline build --release -- --locked
```

The NRO appears under `target/aarch64-skyline-switch/release/`. Leave the `lab` feature off for play. The stage and version tables are checked in. No game archives are distributed.

For the host tests, run the following from `plugin/`.

```sh
rustc +stable --edition=2021 --test src/host_tests.rs -o host_tests
./host_tests --skip layout::tests::the_real_archive --skip layout::tests::after_the_doubles_mod
```

To include both archive tests, set `ASC_ONLINE_BUDDY` to your local original lobby layout archive and `ASC_AFTER_DTM` to its Doubles Training–modified counterpart, then run `./host_tests` without filters.
