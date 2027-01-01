# Callisto Redux

[English](README.md) · **Deutsch**

> [!IMPORTANT]
> **Inoffizielles Fanprojekt.** *G-Police* samt Namen und Markenrechten gehört **Psygnosis / Sony Interactive Entertainment**
> oder den jeweiligen Rechteinhabern. Callisto Redux steht in keiner Verbindung zu ihnen, wird von ihnen weder unterstützt noch
> gebilligt und enthält keine Dateien des Originalspiels. Siehe [Haftungsausschluss](#haftungsausschluss-und-rechte-am-original).

Inoffizielle Modernisierung von *G-Police* (1997) für heutiges Windows, in Rust mit einem Tauri-Launcher. Er übernimmt die
Spieldaten aus deiner eigenen Kopie und startet das originale Spiel verbessert oder so original wie möglich.

![Callisto Redux im Einsatz](docs/images/de/mission.jpg)

**Die Idee:** das Spiel so weit wie möglich modernisieren, ohne die Originaldateien auf der Festplatte zu ändern oder
mitzuliefern. Grafik, HUD, Cockpit, Menüs und Steuerung werden beim Spielen im Speicher verbessert. Eine eigene Kopie des
Spiels ist nötig.

**Neu hier?** Die [bebilderte Anleitung](docs/HOWTO.de.md) führt dich vom Herunterladen bis zum ersten Einsatz.

## Verbessert oder wie 1997

| Verbessert | Wie 1997 |
|---|---|
| ![Markierte Missionsobjekte im neuen HUD](docs/images/de/targets.jpg) | ![Das originale Aussehen](docs/images/like-1997.jpg) |

Die Kisten im linken Bild sind für die Aufnahme zusammengestellt.

- **Bild:** Breitbild 16:10, 16:9 und 21:9 mit richtigem Blickwinkel, volle Fensterauflösung, glatte
  Kanten, hochgerechnete Texturen, leuchtende Lichter und Neonschilder
- **Sichtweite:** bis zu 2,6-mal so weit (rund 1 km statt 390 m), in vier Stufen
- **Bildrate:** so viele Bilder je Sekunde, wie der Bildschirm zeigt; das Spieltempo bleibt gleich
- **HUD:** rundes Radar, Fadenkreuzring, Wegpunkt- und Zielmarken, Zielkarte, Trefferwarnung, nächstes Missionsziel als Text,
  Rahmen um Angreifer und Missionsobjekte
- **Cockpit:** eigenes 3D-Cockpit mit Horizont, Maschinenzustand und Waffen, Warnleuchten, Licht und Spiegelungen aus der Stadt
- **Menüs:** eigene Menüs vor und zwischen den Missionen (Vollversion 1.19), eigenes Pausenmenü, eigene Einstellungen und
  Tastenbelegung
- **Steuerung:** Fliegen mit Maus oder Gamepad

Alles lässt sich einzeln abschalten. **Wie 1997** schaltet alles auf einmal ab: 640x480, 30 Bilder je Sekunde, originales HUD,
originales Cockpit und originale Menüs.

## Loslegen

1. Das ZIP aus den [Releases](https://github.com/xen-uistudio/CallistoRedux/releases) laden, entpacken und `CallistoRedux.exe`
   starten. Die EXE ist nicht signiert, Windows kann beim ersten Start warnen.
2. Spieldaten importieren: CD, Abbild (`iso`, `bin`/`cue`, `img`), ZIP oder Installationsordner, auch per Ziehen und Ablegen.
   Mit der CUE-Datei kommt die CD-Musik mit. Die zweite CD danach importieren, während die erste Fassung ausgewählt ist.
3. **Verbessert** oder **Wie 1997** wählen und auf „Spielen“ klicken.

Auch ein Setup-Paket der Version 1.19 lässt sich einlesen, ohne es zu installieren: die Datei `…Setup-1.bin` wählen (Inno Setup,
LZMA2, jede Datei einzeln gepackt). Andere Setup-Programme einmal installieren und dann den Installationsordner wählen. Musik als `Music\TrackNN.ogg` wird dabei übernommen.

Jede Fassung liegt mit eigenen Spielständen im Ordner `gamedata` neben `CallistoRedux.exe`. Im Launcher lässt sich der Speicherort
auf die Anwendungsdaten umstellen (`%LOCALAPPDATA%\callistoredux.launcher\spiele`), die importierten Fassungen ziehen dabei mit um.

Den Launcher und unsere Menüs gibt es auf Deutsch und Englisch. Stimmen, Filme und Texte des Spiels selbst hängen von der
importierten Fassung ab.

## Stand

- Getestet sind die Demo 1.0 und die Vollversion 1.19 (aus einem Installationsordner) mit Musik, Filmen, Kampagne, Training und
  Spielständen. Echte CDs und Abbilder der Vollversion sind noch nicht geprüft.
- Ohne importierte Musik verlangt die Vollversion wie früher ihre CD.
- In einer unbekannten `GPOLICE.EXE` bleiben HUD, Breitbild, mehr Bilder je Sekunde, Mausflug und Pausenmenü aus, weil sie an
  festen Adressen der bekannten Fassungen hängen.
- Die Demo behält ihre originalen Menüs; F1 öffnet dort unsere Einstellungen.

## Bauen und starten

Nötig sind Rust und die C++-Buildtools von Visual Studio (x86); npm oder tauri-cli braucht es nicht.

    rustup target add i686-pc-windows-msvc
    cd src-tauri
    cargo build --release
    target\i686-pc-windows-msvc\release\CallistoRedux.exe

`CallistoRedux.exe <Spielordner>` startet das Spiel direkt ohne Launcher, `CallistoRedux.exe --import <Quelle> <Zielordner>`
importiert ohne Oberfläche. Der Launcher nutzt WebView2, das zu Windows 11 gehört.

## Wie es funktioniert

Der originale 32-Bit-Code des Spiels läuft direkt in einem eigenen Prozess, den die EXE von sich selbst startet. Wir legen
`GPOLICE.EXE` an ihre feste Adresse 0x400000 und ersetzen DirectDraw, Direct3D, DirectInput, CD-Musik und Registry durch eigene
Fassungen; gezeichnet wird mit OpenGL 3.3.

| Ordner | Inhalt |
| --- | --- |
| `ui` | Oberfläche des Launchers (HTML, CSS, JavaScript ohne Bauschritt) |
| `src-tauri` | das Programm in Rust und die Einstellungen von Tauri |
| `docs` | Anleitung, Bilder und [technische Notizen](docs/technik.md) |
| `third_party` | Lizenzen von Code Dritter |

## Dank

Callisto Redux baut auf den Erfahrungen aus dem Schwesterprojekt Precinct Redux auf, das es ohne
[future_rust_cop](https://github.com/RadiatorTwo/future_rust_cop) von **RadiatorTwo** nicht gäbe. Auch hier gehen
zwei Dateien darauf zurück: der Ersatz für die Registry (`registry.rs`) und der Grundaufbau des DirectDraw-Ersatzes
(`ddraw.rs`). Es steht unter der MIT-Lizenz, siehe `third_party`.

## Haftungsausschluss und Rechte am Original

**Rechte.** *G-Police* ist 1997 bei **Psygnosis** erschienen, das zu Sony gehörte. Alle Rechte am Original, darunter der Name
„G-Police“, Marken, Logos, Urheberrecht, Grafik, Ton, Musik, Videos und Programmcode, liegen bei Psygnosis / Sony Interactive
Entertainment oder den jeweiligen Rechteinhabern. Dieses Projekt erhebt darauf keinerlei Anspruch. Der Name des Originals steht
hier nur, um zu sagen, mit welchem Spiel Callisto Redux funktioniert.

**Keine Verbindung.** Callisto Redux ist ein inoffizielles Fanprojekt. Es steht in keiner Verbindung zu Psygnosis, Sony Interactive
Entertainment oder anderen Rechteinhabern und wird von ihnen weder unterstützt noch gebilligt oder gefördert. Alle übrigen Namen
und Marken gehören ihren Inhabern.

**Keine Spielinhalte.** Weder dieses Repository noch ein Release enthält Dateien des Originalspiels. Nötig ist eine eigene,
rechtmäßig erworbene Kopie. Bitte hier nicht nach Spieldateien fragen und keine weitergeben.

**Bilder.** Die auf den Bildern sichtbare Spielgrafik gehört den Rechteinhabern. Die Bilder zeigen nur, wie Callisto Redux
funktioniert, und fallen nicht unter dessen Lizenz.

**Keine Gewähr.** Das Programm wird so bereitgestellt, wie es ist, ohne jede Gewährleistung, und die Nutzung erfolgt auf eigene
Gefahr. Soweit gesetzlich zulässig, haftet der Autor nicht für Schäden, etwa verlorene Spielstände. Es gelten die Abschnitte 15
bis 17 der [GPLv3](LICENSE).

**Für Rechteinhaber.** Wenn etwas hier deine Rechte verletzt, eröffne bitte ein
[Issue](https://github.com/xen-uistudio/CallistoRedux/issues). Wir kümmern uns zeitnah darum.

## Hoffnung auf ein Release bei GOG

Wir hoffen, dass *G-Police* eines Tages offiziell bei [GOG](https://www.gog.com) neu erscheint, damit jeder das Spiel wieder
einfach und legal kaufen kann. Dann möchten wir auch diese Fassung hier unterstützen. Abstimmen kannst du dafür auf der
[GOG Dreamlist](https://www.gog.com/dreamlist/game/g-police). Das ist nur ein Wunsch: Das Projekt steht in keiner Verbindung zu GOG, und
von solchen Plänen ist uns nichts bekannt.

## Lizenz

Callisto Redux gibt es unter zwei Lizenzen, siehe [LICENSING.md](LICENSING.md) (englisch):

- **[GPLv3](LICENSE)** für alle, kostenlos: benutzen, ändern, weitergeben. Wer eine Fassung weitergibt, muss auch ihren
  Quellcode unter der GPLv3 bereitstellen.
- **[Kommerzielle Lizenz](COMMERCIAL.md#kommerzielle-lizenz)** nach Vereinbarung, zum Beispiel für eine Veröffentlichung ohne
  Quellcode auf Steam oder GOG.

Beide gelten nicht für das Originalspiel: Seine Dateien, auch `GPOLICE.EXE` und CD-Abbilder, gehören nicht in dieses Repository
und nicht in ein Release. Wer die fertige EXE weitergibt, legt `LICENSE`, `LICENSING.md` und den Ordner `third_party` dazu und
nennt, wo der Quellcode steht. Für Beiträge gilt [CONTRIBUTING.md](CONTRIBUTING.md).
