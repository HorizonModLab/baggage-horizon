![Baggage · HorizonModLab](docs/art/cover.png)

# Baggage Horizon 0.1.5

[Download 0.1.5](https://github.com/HorizonModLab/baggage-horizon/releases/tag/v0.1.5) · [Русский](README.md) · [Report an issue](https://github.com/HorizonModLab/baggage-horizon/issues/new/choose) · [All mods](https://github.com/HorizonModLab/horizon-mods)

**Horizon Stable · 13.12.2026 · `7ec3f5b` · Minecraft 26.3**

A quick drag waits for the server to confirm the held stack. Closing the window cancels pending placement. Open cargo refreshes when its contents change elsewhere.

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
cargo test --lib --features horizon-mod-api/testing
cargo clippy --all-targets --features horizon-mod-api/testing -- -D warnings
cargo horizon-mod build
cargo horizon-mod check target/horizon-mod/baggage_horizon.hmod
python3 scripts/bundle.py
```

Select **Stable** in Horizon Launcher. The build identifier is `nightly-2026-12-13-7ec3f5b`. This version targets the official SDK for `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` and Rust 1.99.1. Windows gameplay and dedicated server testing are pending.
