# Scrap Siege

A local co-op arena shooter: one or two survivors hold a factory against a robot
uprising, wave after wave. Everything is drawn and synthesized in code, so the
game is a single executable with no asset files.

Written in Rust with [macroquad](https://github.com/not-fl3/macroquad) and
[gilrs](https://gitlab.com/gilrs-project/gilrs) for gamepads.

Built with AI assistance: the code was largely written by
[Claude Code](https://claude.com/claude-code), directed and play-tested by me.

## Playing

```sh
cargo run --release
```

**Co-op is the main mode.** Both players share one screen. When a player goes down,
the other one stands next to them to revive them before the bleed-out ring runs out.
A player who bleeds out comes back at the next wave. The game ends only when nobody
is left standing.

After every wave, each player picks one of three upgrade cards at the **Workbench**:
new weapons, perks, and co-op perks such as Field Medic or Buddy System.

### Controls

| | Solo | Player 1 (co-op) | Player 2 (co-op) | Gamepad |
|---|---|---|---|---|
| Move | WASD / arrows | WASD | arrows | left stick / d-pad |
| Fire | Space / J | Space | M / R-Ctrl / Num0 | right stick (aim + fire), A, RT |
| Dash | Shift / K | L-Shift | `,` / R-Shift | B / LT |
| Weapon | Q / E, 1–7 | Q / E | `.` / `/` | LB / RB |
| Pause | P / Esc | P / Esc | P / Esc | Start |

With **Keyboard aim: Hold while firing** (default), you keep facing the same way
while you hold fire, so you can back away and shoot at the same time.

### Gamepads

Gamepads work out of the box (through [gilrs](https://gitlab.com/gilrs-project/gilrs),
in the browser version through the browser's Gamepad API), with no setup and no Steam
needed: plug one in and play. In co-op with two gamepads, each player gets one, in the
order they were connected. In the browser, a gamepad only shows up after you press one
of its buttons while the page is open.

**Playing through Steam** (e.g. the `.exe` added as a non-Steam game): if the game
doesn't react to your gamepad there, open the game's controller settings in Steam
(*Properties → Controller*) and switch on **Use Steam Input Translation**. Steam then
passes your gamepad on as a standard (Xbox-style) gamepad, which the game recognises.

### Robots

| | |
|---|---|
| **Grunt** | Melee walker. |
| **Skitter** | Small, fast, arrives in packs of three. |
| **Gunner** | Keeps its distance and fires plasma bolts. |
| **Bomber** | Rolls up and self-destructs. Also explodes when destroyed, so use it against the crowd. |
| **Juggernaut** | Boss every fifth wave. Slams, fires bolt fans and releases Skitters. |

### Weapons

Rivet Gun (unlimited), Nailer, Scrap Cannon, Arc Caster (chain lightning),
EMP Charge (stuns robots, harmless to humans), Sentry Kit, Plasma Lance (piercing).

Red fuel drums explode, and shots fly over conveyor belts, which block movement.

## Windows build

Builds a portable `dist/ScrapSiege.exe` from Linux. It's a single file with no
installer: copy it anywhere and double-click it. The icon is drawn in code
(`src/icon.rs`) and embedded by `build.rs`.

```sh
sudo pacman -S mingw-w64-gcc        # once (Arch; other distros: "mingw-w64")
./scripts/build-windows.sh
```

**Testing on Linux:** `wine dist/ScrapSiege.exe`, or through Steam/Proton:
*Games → Add a Non-Steam Game → Browse →* pick the `.exe`. Then open its
*Properties → Compatibility*, tick *Force the use of a specific Steam Play
compatibility tool* and choose *Proton Experimental*. If your gamepad doesn't work
there, switch on Steam Input Translation (see [Gamepads](#gamepads)).

## Browser version

The game also runs in desktop browsers, with keyboard and gamepads (no touch controls).
`web/` is a Cloudflare Worker that only serves the static files, no server code.

```sh
rustup target add wasm32-unknown-unknown   # once
./scripts/build-web.sh                     # builds into web/public/
cd web
npm install                                # once; wrangler needs Node 22+
npx wrangler dev                           # try it at http://localhost:8787
npx wrangler deploy                        # publish to your Cloudflare account
```

## Development

```sh
cargo test      # simulation, arenas, waves, revives, sound synthesis
cargo clippy
```

To capture a screenshot of a scripted run (handy for checking visuals):

```sh
SCRAP_SIEGE_SHOT="arena=2;players=2;frames=1500;shot=out.png" cargo run --release
SCRAP_SIEGE_SHOT="menu=1;shot=menu.png" cargo run --release
SCRAP_SIEGE_SHOT="cards=1;frames=5000;shot=cards.png" cargo run --release
```

| File | Contents |
|---|---|
| `src/game.rs` | The whole simulation (fixed 60 Hz, no rendering): players, robots, shots, waves, revives |
| `src/robots.rs`, `src/weapons.rs`, `src/cards.rs` | Roster data and wave composition: the place to tune balance |
| `src/arena.rs` | The five arena layouts (ASCII, easy to edit) and tile collision |
| `src/nav.rs` | Flow-field pathfinding toward the nearest standing player |
| `src/art.rs`, `src/render.rs`, `src/hud.rs` | All drawing, from primitives |
| `src/audio.rs` | Synthesized sound effects |
| `src/input.rs` | Keyboard layouts and gamepads |
| `src/app.rs` | Menu, game session, results screen |
| `src/icon.rs`, `build.rs` | App icon, embedded into the Windows `.exe` |

### Adding an arena

Copy an entry in `ARENAS` in `src/arena.rs`. Each layout is 30 × 17 characters:
`#` wall, `c` crate, `m` machine, `F` furnace, `=` conveyor, `.` floor,
`:` grating, `H` robot hatch (on the border), `1`/`2` player starts and `f` fuel
drum. `cargo test` checks that the border is closed and that every hatch can
reach the players.

## License

MIT, see [LICENSE](LICENSE).
