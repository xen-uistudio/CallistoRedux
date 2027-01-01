# Callisto Redux

**English** · [Deutsch](README.de.md)

> [!IMPORTANT]
> **Unofficial fan project.** *G-Police*, including its name and trademark rights, belongs to **Psygnosis / Sony Interactive
> Entertainment** or the respective owners. Callisto Redux is not affiliated with, endorsed or supported by them and contains
> no files of the original game. See the [disclaimer](#disclaimer-and-rights-to-the-original-game).

An unofficial modernisation of *G-Police* (1997) for today's Windows, written in Rust with a Tauri launcher. It takes the
game data from your own copy and starts the original game enhanced or as original as possible.

![Callisto Redux in a mission](docs/images/en/mission.jpg)

**The idea:** modernise the game as far as possible without changing the original files on your disk and without shipping
any of them. Graphics, HUD, cockpit, menus and controls are improved in memory while you play. You need your own copy of
the game.

**New here?** The [illustrated guide](docs/HOWTO.md) takes you from the download to your first mission.

## Enhanced or like 1997

| Enhanced | Like 1997 |
|---|---|
| ![Marked mission objects in the new HUD](docs/images/en/targets.jpg) | ![The original look](docs/images/like-1997.jpg) |

The crates in the left picture were arranged for the screenshot.

- **Picture:** widescreen 16:10, 16:9 and 21:9 with the correct field of view, full window resolution, smooth
  edges, upscaled textures, glowing lights and neon signs
- **View distance:** up to 2.6 times as far (about 1 km instead of 390 m), in four steps
- **Frame rate:** as many frames per second as your display shows; game speed stays the same
- **HUD:** round radar, crosshair ring, waypoint and target markers, target card, hit warnings, the next objective as text,
  frames around attackers and mission objects
- **Cockpit:** a 3D cockpit of our own with horizon, craft status and weapons displays, warning lamps, light and
  reflections from the city
- **Menus:** own menus before and between missions (full version 1.19), own pause menu, settings and key bindings
- **Controls:** fly with mouse or gamepad

Everything can be switched off individually. **Like 1997** switches it all off at once: 640x480, 30 frames per second,
original HUD, cockpit and menus.

## Getting started

1. Download the ZIP from the [releases](https://github.com/xen-uistudio/CallistoRedux/releases), extract it and start
   `CallistoRedux.exe`. It is not signed, so Windows may show a warning the first time.
2. Import the game data: CD, image (`iso`, `bin`/`cue`, `img`), ZIP or installation folder, also by drag and drop. Choosing
   the CUE file brings the CD music along. Import the second CD afterwards, while the first version is selected.
3. Choose **Enhanced** or **Like 1997** and click "Play".

A setup package of version 1.19 can be read without installing it: choose the file `…Setup-1.bin` (Inno Setup, LZMA2, each file
packed on its own). Run any other setup program once, then choose the installed folder.
Music stored as `Music\TrackNN.ogg` is taken along.

Each version lives with its own saved games in the folder `gamedata` next to `CallistoRedux.exe`. In the launcher you can change
the location to the application data (`%LOCALAPPDATA%\callistoredux.launcher\spiele`); imported versions move along.

The launcher and our menus are available in English and German. Voices, movies and texts of the game itself depend on the
imported version.

## Status

- Tested with the demo 1.0 and the full version 1.19 (from an installed folder) with music, movies, campaign, training and
  saved games. Real CDs and images of the full version have not been checked yet.
- Without imported music the full version asks for its CD, as it always did.
- With an unknown `GPOLICE.EXE`, the HUD, widescreen, higher frame rate, mouse flight and pause menu stay off, because they
  depend on fixed addresses of the known versions.
- The demo keeps its original menus; F1 opens our settings there.

## Build and run

You need Rust and the Visual Studio C++ build tools (x86), but neither npm nor tauri-cli.

    rustup target add i686-pc-windows-msvc
    cd src-tauri
    cargo build --release
    target\i686-pc-windows-msvc\release\CallistoRedux.exe

`CallistoRedux.exe <game folder>` starts the game directly without the launcher,
`CallistoRedux.exe --import <source> <target folder>` imports without a user interface. The launcher uses WebView2, which is
part of Windows 11.

## How it works

The original 32-bit code of the game runs directly in a process of its own, which the EXE starts from itself. We place
`GPOLICE.EXE` at its fixed address 0x400000 and replace DirectDraw, Direct3D, DirectInput, CD audio and the registry with
our own versions; the picture is drawn with OpenGL 3.3.

| Folder | Contents |
| --- | --- |
| `ui` | the launcher's user interface (HTML, CSS, JavaScript without a build step) |
| `src-tauri` | the program in Rust and the Tauri settings |
| `docs` | guide, screenshots and [technical notes](docs/technik.md) (German) |
| `third_party` | licences of third-party code |

## Thanks

Callisto Redux builds on the experience from its sibling project Precinct Redux, which would not exist without
[future_rust_cop](https://github.com/RadiatorTwo/future_rust_cop) by **RadiatorTwo**. Two files here go back to it
as well: the registry replacement (`registry.rs`) and the basic structure of the DirectDraw replacement (`ddraw.rs`). It is
under the MIT licence, see `third_party`.

## Disclaimer and rights to the original game

**Rights.** *G-Police* was released in 1997 by **Psygnosis**, which belonged to Sony. All rights to the original game,
including the name "G-Police", trademarks, logos, copyright, graphics, sound, music, videos and program code, belong to
Psygnosis / Sony Interactive Entertainment or the respective owners. This project claims no rights to any of it. The name of
the original is used only to say which game Callisto Redux works with.

**No affiliation.** Callisto Redux is an unofficial fan project. It is not affiliated with, endorsed, sponsored or supported by
Psygnosis, Sony Interactive Entertainment or any other rights holder. All other names and trademarks belong to their owners.

**No game content.** Neither this repository nor any release contains files of the original game. You need your own, legally
acquired copy. Please do not ask for game files here and do not share them.

**Screenshots.** The game graphics visible in the screenshots belong to the rights holders. The screenshots only show how
Callisto Redux works and are not covered by its licence.

**No warranty.** The program is provided as is, without any warranty, and you use it at your own risk. To the extent permitted
by law, the author is not liable for damage such as lost saved games. The terms of the [GPLv3](LICENSE), sections 15 to 17,
apply.

**For rights holders.** If you believe something here infringes your rights, please open an
[issue](https://github.com/xen-uistudio/CallistoRedux/issues). We will look into it promptly.

## Hoping for a GOG release

We hope that *G-Police* will one day be officially re-released on [GOG](https://www.gog.com), so that everyone can easily buy
the game legally again. If that happens, we would like to support that version here too. You can vote for it on the
[GOG Dreamlist](https://www.gog.com/dreamlist/game/g-police). This is only a wish: the project has no connection to GOG, and we know of no
such plans.

## Licence

Callisto Redux is available under two licences, see [LICENSING.md](LICENSING.md):

- **[GPLv3](LICENSE)** for everyone, free of charge: use it, change it, pass it on. If you pass on a version, its source
  code must be available under the GPLv3 too.
- **[Commercial licence](COMMERCIAL.md)** by agreement, for example for a closed-source release on Steam or GOG.

Neither covers the original game: its files, including `GPOLICE.EXE` and CD images, must not be added to this repository or
to a release. If you pass on the compiled EXE, include `LICENSE`, `LICENSING.md` and the `third_party` folder and say where
the source code is. For contributions see [CONTRIBUTING.md](CONTRIBUTING.md).
