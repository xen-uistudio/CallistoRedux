# How to play Callisto Redux

**English** · [Deutsch](HOWTO.de.md) · [Back to the README](../README.md)

From the download to your first mission. You need Windows and your own copy of *G-Police* (1997); Callisto Redux contains no
game files.

1. [Download and start](#1-download-and-start)
2. [Import your game](#2-import-your-game)
3. [Settings and controls](#3-settings-and-controls)
4. [Start a mission](#4-start-a-mission)
5. [In the mission](#5-in-the-mission)
6. [Pause, save and load](#6-pause-save-and-load)
7. [If something does not work](#7-if-something-does-not-work)

## 1. Download and start

1. Download the ZIP from the [latest release](https://github.com/xen-uistudio/CallistoRedux/releases/latest).
2. Extract it to a folder of your choice.
3. Start `CallistoRedux.exe`.

The EXE is not signed, so Windows may show a warning the first time. Nothing needs to be installed. The launcher uses
WebView2, which is part of Windows 11.

## 2. Import your game

![The launcher before the import](images/en/launcher-import.jpg)

You can switch between German and English at the top right. Then choose one of these ways:

- **Choose file**: a CD image (`iso`, `bin`/`cue`, `img`) or a ZIP. Choose the CUE file to bring the music along.
  For a setup package of version 1.19, choose the file `…Setup-1.bin`.
- **Choose CD or folder**: your CD or a folder with the installed game
- **Drag and drop**: drop the file or folder onto the window

Import the second CD afterwards, while the first version is selected. The launcher copies the files it needs; your original is
not changed.

Game data and saved games are kept in the folder `gamedata` next to `CallistoRedux.exe`. Under **Location** you can switch to the
application data of your Windows account; anything already imported moves along. The data also goes there if the program's folder
cannot be written to, if you start the EXE straight from the ZIP, or if an earlier version has already put it there.

![The launcher is ready](images/en/launcher-ready.jpg)

When it says "Ready for take-off", choose how you want to play and click **Play**:

- **Enhanced**: widescreen, smooth motion, new HUD, cockpit and menus
- **Like 1997**: as close to the original as possible

## 3. Settings and controls

![Settings in the launcher](images/en/launcher-settings.jpg)

The defaults are a good start. These are worth a look:

| Setting | What it does |
|---|---|
| Brightness | turn it up if the city is too dark for you |
| Picture format | 4:3, 16:10, 16:9 or 21:9; widescreen shows more of the world |
| View distance | from "Like 1997" to "Maximum" |
| Smooth edges | calmer edges; switch it off if the game runs slowly |
| Sharpen textures | clearer walls, signs and windows up close; needs "Smooth textures" |
| Glow | lights, neon and fire get a soft glow |
| Modern HUD, cockpit, menus | switch off to get the original look |
| Fly with the mouse | switch off to steer with the keyboard as in the original |

![Key bindings in the launcher](images/en/launcher-controls.jpg)

Every action can have two keys or mouse buttons. Click a field and press the new key; a right-click clears it. "Default keys"
restores everything.

| Key | Action |
|---|---|
| Mouse | steer |
| W | thrust, press twice for the afterburner |
| S | reverse, press twice to stop |
| E or Space / Q or X | climb / descend |
| A / D | roll left / right |
| Left mouse button | fire |
| Mouse wheel | change weapon |
| Right mouse button or C | lock target |
| Left Shift | air brake |
| V | change view |
| Esc | pause |

A gamepad works too: the left stick steers, RT and LT control thrust, RB or A fires, B locks the target, Start pauses.

## 4. Start a mission

Enter, Esc or a click skips the movies. Then the main menu appears:

![The main menu](images/en/menu.jpg)

**New campaign** starts the story, **Training** lets you practise. After the briefing you choose your weapons with the arrow keys
and click **Start mission**:

![Choosing weapons](images/en/weapons.jpg)

The demo has its original menus instead; F1 opens our settings there.

## 5. In the mission

![In the mission](images/en/mission.jpg)

- **Top left:** your next objective and the distance to it.
- **Centre:** speed on the left, altitude on the right. The yellow diamond shows the way to the waypoint.
- **Bottom left:** the radar and the state of your hull.
- **Bottom right:** the selected weapon and its ammunition.

Mission objects have a yellow frame that says what to do, and a grey one once they are done. Whoever attacks you gets a red
frame with a health bar. The card at the top right shows the locked target:

![Marked mission objects, arranged for this picture](images/en/targets.jpg)

## 6. Pause, save and load

![The pause menu](images/en/pause.jpg)

**Esc** pauses the mission. Settings and controls can be changed here too. You save between missions with **Save game**, once you
have completed at least one. **Load game** in the main menu brings it back.

## 7. If something does not work

- **The import finds no game:** the source must contain `GPOLICE.EXE`. If the launcher reports an
  installer, it cannot unpack it; install it once and choose the installed folder.
- **The game asks for the CD:** the music is missing. Import the CUE file or a folder that contains the music.
- **The game runs slowly:** switch off "Smooth edges" and "Glow", reduce the view distance or make the window smaller.
- **Anything else:** open an [issue](https://github.com/xen-uistudio/CallistoRedux/issues) and attach `callistoredux.log` from
  the game folder shown in the launcher under "Game version". Please never attach game files.

---

*G-Police*, including its name, trademarks and the graphics visible in these screenshots, belongs to Psygnosis / Sony Interactive
Entertainment or the respective owners. The screenshots only show how to use Callisto Redux and are not covered by its licence.
This is an unofficial fan project, see the [disclaimer](../README.md#disclaimer-and-rights-to-the-original-game).
