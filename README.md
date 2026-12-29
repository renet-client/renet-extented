# ReNet Extented

> In active devlopement [Unfinished]

An extended, feature-rich DDNet-compatible client written in Rust and built on top of **ReNet**. ReNet Extented combines original features with popular ideas from other clients for everyday gameplay across Linux, Windows, macOS, and Android.

## Features

ReNet Extented adds a dedicated **Settings → Extented** menu, extra key binds in **Settings → Controls → ReNet Extented**, and tee **Profiles** in **Settings → Profiles**, including:

- **Visuals** — custom fonts and font scaling, hammer modes, animated hammer hit effects, jump height indicator, nameplate status/ping/flags, menu & cursor FX, floating chat, mention bubbles, hook wheel, freeze timer, detailed votes, frozen tees panel, tile outlines, RGB colors, tee trails, color correction, color blindness compensation, pistol FX, motion blur, screen stretch, and more.
- **QoL** — accidental press protection, enhanced chat (message actions, text selection, command hints, layout fixing, scroll history, draft saving, and live translation), customizable info panel, toast notification center, desktop notifications, auto-replies, chat filter, vote queue & auto-F4, and profile management.
- **Bind wheel** — radial command wheel with custom icons, sector colors, opening animations, and an interactive preview editor.
- **Network & Input** — configurable input prediction modes and modifiers, Snap Tap, A/D micro-tap, input debounce, Gores mode, anti-latency tools, improved anti-ping smoothing, and world/effect prediction.

For the full list of features and options, see [docs/features.md](docs/features.md).

## Building

Detailed prerequisites, platform toolchains, and environment variables are documented in [docs/build.md](docs/build.md).

Quick dev build for the current host platform:

```sh
python3 scripts/dev.py
```

Release build or Android (`arm64-v8a`) APK:

```sh
python3 scripts/dev.py --release
python3 scripts/dev.py -a
```

Self-contained portable release archives can be built with `python3 scripts/release.py`. See also [docs/map.md](docs/map.md) for crate architecture and [docs/resources.md](docs/resources.md) for assets and dependencies.

## Special Thanks

Special thanks to the projects and communities that inspired and shaped ReNet Extented:

- **Best Client**
- **Nova Client**
- **T-Client**
- **QmClient**
- **ReNet**, **DDNet**, **DDRace**, and **Teeworlds**

## Community

- **Discord:** [Join the ReNet Discord server](https://discord.gg/NcYVANTs8P)

## Community

- **Discord:** [Join the ReNet Discord server](https://discord.gg/NcYVANTs8P)

## License

- **ReNet Extented:** [MIT License](LICENSE) (`Copyright (c) 2026 shareui`).
- **ReNet:** [MIT License](LICENSE) (`Copyright (c) 2026 shareui`).
- **DDRaceNetwork / DDRace / Teeworlds:** zlib license (upstream code and embedded server — see [LICENSE](LICENSE)).
- **Game assets:** Upstream `data/` content (excluding fonts, skins, languages, and external assets with their own licenses, such as SIL OFL 1.1 for bundled fonts) is licensed under [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/): see [LICENSE](LICENSE) for full notices.
