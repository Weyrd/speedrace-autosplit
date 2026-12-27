# AutoSplitter Speedrace WASM

One `.wasm` per game. Read .lss file at run time.

## Layout

| Folder                  | What it is                                                                                                                                                            |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `autosplit-engine/`     | Shared, game-agnostic core (the `Game` trait + `run` loop, timer/IGT contract, settings parsing, counters, .NET/Mono memory helpers). Every game crate depends on it. |
| `autosplit-tester/`     | Native CLI host that mirrors speedrace-app, loads a `.wasm` + a `.lss` and prints splits/vars.                                                                        |
| `autosplit-gui-tester/` | Native GUI host (egui) -> same runtime as the app, with live counters, segment progress, and a filterable log.                                                        |

## Prerequisites (once)

```bash
rustup target add wasm32-unknown-unknown
```

## Build a specific game's wasm

Build in the game directory direclty.

```bash
cd celeste-autosplitter   # or <game>-autosplitter
cargo build --release
# outuput -> target/wasm32-unknown-unknown/release/celeste_autosplitter.wasm
```

## Test it against the real game (CLI)

```bash
cd autosplit-tester
cargo run --release -- \
  ../celeste-autosplitter/target/wasm32-unknown-unknown/release/celeste_autosplitter.wasm \
  "path/to/category.lss"
```

Then launch the game and play. The tester prints the parsed `Config:` line, backend detection, and `SPLIT name segment=… total=…` per split.
/!\ On Windows the tester exe locks while running sostop it
before rebuilding (`taskkill //F //IM autosplit-tester.exe`).

### GUI tester

For a graphical view :

```bash
cd autosplit-gui-tester
cargo run --release
```

In the window: **Load .wasm**, then **Load .lss**.
Launch the game: the attach dot turns green. the segment list highlights the current split etc.

![GUI tester](docs/GUI_tester.png)


## Deploy

CI builds and publishes the wasm automatically wityh `.github/workflows/build-wasm.yml`.
a change under `autosplit-engine/` rebuilds all games.

Each game crate must carry its own `.cargo/config.toml` (target + rustflags) because CI builds from inside the crate dir with no `--target` flag.

To ship a released wasm: download it and upload it as the game's autosplitter in speedrace-back.

## Add a new game

implement the `autosplit-engine` `Game` trait (memory reads + split)
the engine handles attach, settings, the tick loop, and the timer contract. Copy
`celeste-autosplitter/`'s shape.
