![Baggage · HorizonModLab](docs/art/cover.png)

# Baggage Horizon 0.1.2

[Download 0.1.2](https://github.com/HorizonModLab/baggage-horizon/releases/tag/v0.1.2) · [Русский](README.md) · [Report an issue](https://github.com/HorizonModLab/baggage-horizon/issues/new/choose) · [All mods](https://github.com/HorizonModLab/horizon-mods)

A six-legged chest with 27 slots that follows its owner and collects nearby items.

The server now handles clicks, split stacks, Shift-click, hotbar swaps and drag distribution in a single transaction per gesture. Existing inventories stay with their owners.

## Install on Horizon for Minecraft 26.3

1. Back up your saves and close the game. Download the ZIP from [Releases](https://github.com/HorizonModLab/baggage-horizon/releases). Extract the ZIP and keep `baggage_horizon.hmod` intact.
2. Place the single `.hmod` in the instance's `horizon-native-mods` directory beside `options.txt`. Remove older copies first. Install the same build on clients and server.
3. Review the native code before allowing the launcher to compile it. Enable the mod in Horizon Launcher. Start with a new test world.

## First steps

Use `/give @s baggage_horizon:carrier` and right-click clear ground. Right-click the companion to open it. Sneak and right-click to pack it away. Use `/baggage call` to recall an active companion.

Storage belongs to the player in this world. Handing the carrier to another player does not transfer your items. Empty it before removing the mod.

An independent adaptation inspired by [Luggage](https://www.curseforge.com/minecraft/mc-mods/luggage).

## Build and verification

Use Rust with the 2024 edition, Python 3.11 or newer and `cargo-horizon-mod`. Follow the resource preparation steps above, if applicable. Checked-in assets can be used as supplied.

```sh
cargo horizon-mod check
cargo fmt --check
cargo test --lib
cargo clippy --all-targets -- -D warnings
cargo horizon-mod build
cargo horizon-mod check target/horizon-mod/baggage_horizon.hmod
python3 scripts/bundle.py
```

The manifest pins Horizon revision `f4216ecd81025f6749d16a7eeee58aed6bc058a5`. The official SDK must be available to use these commands. The first packages were checked on Linux with local tools, with WIT generation and named Unicode lookup for SNBT disabled, and without registry signature verification by the local packager. Windows gameplay and dedicated servers still need testing.
