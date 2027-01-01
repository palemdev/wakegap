# The page on itch.io

The page is [strikeside.itch.io/wakegap](https://strikeside.itch.io/wakegap). An agent makes each release, and only after the owner's go-ahead for that very release. The same holds for changing the page.

## Each release

1. Commit, merge and push to `main`.
2. Run `tools/publish --approved COMMIT` in a clean checkout. It runs `tools/check`, builds both downloads, tries them with `tools/release/check`, and uploads them with `butler`. The checkout needs `voices/pilots.voices`, see [VOICES.md](VOICES.md). It takes about two minutes.
3. On a Mac with [Trailbrake's toolchain](https://github.com/palemdev/trailbrake/blob/main/docs/MACOS.md), check out the same commit, put `voices/pilots.voices` there, and run `tools/release/macos` and then `tools/release/check-macos`. If the release is already out from an older commit with the same game, give its version: `WAKEGAP_VERSION='alpha 2026-12-30 b2ed6e5' tools/release/macos`.
4. Bring `target/release/macos-handover.tar` to the PC over the local network, compare its sum, and run `tools/publish --mac FILE --approved COMMIT`. COMMIT is the release that is out.
5. Update the description below and on the page if it is no longer true.

| Script | What it does |
|---|---|
| `tools/release/linux` | Packs the proved game with Valve's SDL, for Linux with glibc 2.34 or later |
| `tools/release/windows` | Builds the game with stock Rust, **without proofs**, using Trailbrake's toolchain for Windows |
| `tools/release/macos` | Builds the game with stock Rust, **without proofs**, for Macs with Apple's processor from macOS 12 on, and signs it with the owner's Developer ID. MoltenVK translates Vulkan to Metal |
| `tools/release/check-macos` | Starts the app out of sight, provokes three failures, draws pictures, and runs the tests. `tools/publish --mac` then compares the simulation's bits with those of Linux |
| `tools/release/check` | Starts both downloads out of sight: on this PC, in Ubuntu 22.04 with `podman`, and under Proton's Wine. The simulation has to give the same bits on Windows |

Wine isn't Windows. Nobody has tried the game on a real Windows PC yet.

On the Mac, no check opens a real window, plays sound or uses a mouse. The app isn't sent to Apple for its check, as for Trailbrake, so macOS warns who downloads it with a browser.

## The page's settings

It was made on 2026-12-30 in a browser that is signed in as StrikeSide.

| Field | Value |
|---|---|
| Title | Wakegap |
| Short description | An early air traffic control game: guide them in on the radar, and run the tower |
| Classification, kind | Game, downloadable |
| Release status | In development |
| Pricing | No payments |
| Genre, tags | Simulation. `flight`, `management`, `3d`, `singleplayer`, `air-traffic-control` |
| AI generation disclosure | Yes: code, graphics, sounds (the pilots' voices, by ElevenLabs), and text. The other sounds are made by the code. |
| Community | Comments |
| Visibility | Public, with "Unlisted in search & browse", as for Trailbrake |

Cover and screenshots are in [assets/itch](../assets/itch). They are pictures that the game drew itself. Only the logo, the name and the darker top of the cover were added.

## The description

> **Wakegap is an early test version of an air traffic control game.** You guide arrivals onto the runway and departures out by their gates, on a radar like the real ones. Keep them 3 miles or 1,000 ft apart, and further apart behind a heavy aircraft: the space that its wake needs is what the game is named after.
>
> **Seven shifts,** from eight arrivals without wind to a rush hour. In the last three you also run the tower, by day, on a rainy night and in fog: clear aircraft to land, line them up, and let them taxi between stand and runway. At any time you can look out of the tower and watch your own traffic in 3D.
>
> **Give orders** with the mouse, or type them in a controller's short form: `MWE308 L270 A40 S180 ILS`. The pilots read them back over the radio, in three voices, take a moment, and refuse what they can't do.
>
> **Start**
>
> - Windows: the itch app is the easiest way. If you download it with a browser, unpack the whole zip and start `Wakegap.exe`. Windows may show "Windows protected your PC", because the game isn't signed yet. Choose "More info" and then "Run anyway".
> - Mac: unpack it and open Wakegap. macOS may say that it can't check the app, because Apple hasn't seen it. Then open System Settings, "Privacy & Security", scroll down and choose "Open Anyway".
> - Linux: unpack it and run `./Wakegap`.
>
> **You need**
>
> - Windows 10 or 11, or a Linux from about 2022 or later with a processor that has AVX2, or a Mac with Apple's own processor (M1 or later) and macOS 12 or later
> - On Windows and Linux, a graphics card with Vulkan 1.3, and its newest driver
> - A mouse and a keyboard
>
> Begin with "First shift". Escape opens the pause, F11 changes between full screen and a window (on a Mac, F11 may show the desktop instead), and `README.txt` lists all controls.
>
> **Windows and Mac:** the Windows version has only been tried under Wine so far, and the Mac version only by automatic tests. Please tell me how they run.
>
> **Something wrong?** Write a comment with what happened and the version from `README.txt`. The game sends nothing by itself.
>
> The airport, the airlines and the aircraft are made up. The code, the texts, the logo and the shapes were made with the help of AI, and the pilots' voices are made by AI.
