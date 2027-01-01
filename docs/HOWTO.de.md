# So spielst du Callisto Redux

[English](HOWTO.md) · **Deutsch** · [Zurück zur README](../README.de.md)

Vom Herunterladen bis zum ersten Einsatz. Du brauchst Windows und deine eigene Kopie von *G-Police* (1997); Callisto Redux enthält
keine Spieldateien.

1. [Herunterladen und starten](#1-herunterladen-und-starten)
2. [Spiel importieren](#2-spiel-importieren)
3. [Einstellungen und Steuerung](#3-einstellungen-und-steuerung)
4. [Mission starten](#4-mission-starten)
5. [Im Einsatz](#5-im-einsatz)
6. [Pause, Speichern und Laden](#6-pause-speichern-und-laden)
7. [Wenn etwas nicht klappt](#7-wenn-etwas-nicht-klappt)

## 1. Herunterladen und starten

1. Lade das ZIP aus dem [neuesten Release](https://github.com/xen-uistudio/CallistoRedux/releases/latest).
2. Entpacke es in einen Ordner deiner Wahl.
3. Starte `CallistoRedux.exe`.

Die EXE ist nicht signiert, Windows kann beim ersten Start warnen. Installieren musst du nichts. Der Launcher benutzt
WebView2, das zu Windows 11 gehört.

## 2. Spiel importieren

![Der Launcher vor dem Import](images/de/launcher-import.jpg)

Rechts oben wechselst du zwischen Deutsch und Englisch. Danach hast du die Wahl:

- **Datei wählen**: ein CD-Abbild (`iso`, `bin`/`cue`, `img`) oder eine ZIP. Mit der CUE-Datei kommt auch die Musik mit.
  Bei einem Setup-Paket der Version 1.19 wählst du die Datei `…Setup-1.bin`.
- **CD oder Ordner wählen**: deine CD oder ein Ordner mit dem installierten Spiel
- **Ziehen**: Datei oder Ordner mit der Maus auf das Fenster ziehen

Die zweite CD importierst du danach, während die erste Fassung ausgewählt ist. Der Launcher kopiert die nötigen Dateien, dein
Original bleibt unverändert.

Die Spieldaten und Spielstände liegen im Ordner `gamedata` neben `CallistoRedux.exe`. Unter **Speicherort** kannst du auf die
Anwendungsdaten deines Windows-Kontos umstellen, bereits Importiertes zieht mit um. Dort landen die Daten auch, wenn sich neben der
EXE nicht schreiben lässt, du sie direkt aus der ZIP startest oder sie schon aus einer früheren Version dort liegen.

![Der Launcher ist bereit](images/de/launcher-ready.jpg)

Steht dort „Bereit zum Abheben“, wählst du die Spielweise und klickst auf **Spielen**:

- **Verbessert**: Breitbild, flüssige Bewegung, neues HUD, Cockpit und neue Menüs
- **Wie 1997**: so nah am Original wie möglich

## 3. Einstellungen und Steuerung

![Einstellungen im Launcher](images/de/launcher-settings.jpg)

Die Vorgaben passen für den Anfang. Diese Punkte lohnen einen Blick:

| Einstellung | Wirkung |
|---|---|
| Helligkeit | höher stellen, wenn dir die Stadt zu dunkel ist |
| Bildformat | 4:3, 16:10, 16:9 oder 21:9; im Breitbild siehst du mehr von der Welt |
| Sichtweite | von „Wie 1997“ bis „Maximal“ |
| Kanten glätten | ruhigere Kanten; ausschalten, wenn das Spiel langsam läuft |
| Texturen schärfen | klarere Wände, Schilder und Fenster aus der Nähe; braucht „Texturen glätten“ |
| Leuchten | Lichter, Neon und Feuer bekommen einen Schein |
| Modernes HUD, Cockpit, Menüs | ausschalten für das Aussehen des Originals |
| Mit der Maus fliegen | ausschalten, um wie im Original mit den Tasten zu lenken |

![Tastenbelegung im Launcher](images/de/launcher-controls.jpg)

Jede Aktion kann zwei Tasten oder Maustasten haben. Klicke auf ein Feld und drücke die neue Taste; ein Rechtsklick löscht sie.
„Standardbelegung“ stellt alles zurück.

| Taste | Wirkung |
|---|---|
| Maus | lenken |
| W | Schub, doppelt gedrückt Nachbrenner |
| S | rückwärts, doppelt gedrückt Stopp |
| E oder Leertaste / Q oder X | steigen / sinken |
| A / D | nach links / rechts rollen |
| Linke Maustaste | Feuer |
| Mausrad | Waffe wechseln |
| Rechte Maustaste oder C | Ziel erfassen |
| Umschalt links | Luftbremse |
| V | Ansicht wechseln |
| Esc | Pause |

Ein Gamepad geht auch: Der linke Stick lenkt, RT und LT geben Schub, RB oder A feuert, B erfasst das Ziel, Start ist die Pause.

## 4. Mission starten

Filme überspringst du mit Enter, Esc oder einem Mausklick. Danach erscheint das Hauptmenü:

![Das Hauptmenü](images/de/menu.jpg)

**Neue Kampagne** beginnt die Geschichte, im **Training** kannst du üben. Nach der Einsatzbesprechung wählst du mit den
Pfeiltasten deine Waffen und klickst auf **Mission starten**:

![Die Waffenauswahl](images/de/weapons.jpg)

Die Demo hat stattdessen ihre originalen Menüs; F1 öffnet dort unsere Einstellungen.

## 5. Im Einsatz

![Im Einsatz](images/de/mission.jpg)

- **Links oben:** dein nächstes Ziel und die Entfernung dorthin.
- **Mitte:** links das Tempo, rechts die Höhe. Die gelbe Raute zeigt den Weg zum Wegpunkt.
- **Links unten:** das Radar und der Zustand deiner Hülle.
- **Rechts unten:** die gewählte Waffe und ihre Munition.

Missionsobjekte haben einen gelben Rahmen, der sagt, was zu tun ist; ist es erledigt, wird er grau. Wer dich angreift, bekommt
einen roten Rahmen mit Zustandsbalken. Die Karte rechts oben zeigt das erfasste Ziel:

![Markierte Missionsobjekte, für das Bild zusammengestellt](images/de/targets.jpg)

## 6. Pause, Speichern und Laden

![Das Pausenmenü](images/de/pause.jpg)

**Esc** hält die Mission an. Auch hier änderst du Einstellungen und Steuerung. Gespeichert wird zwischen den Missionen mit
**Spielstand speichern**, sobald du mindestens eine geschafft hast. **Spielstand laden** im Hauptmenü holt den Stand zurück.

## 7. Wenn etwas nicht klappt

- **Der Import findet kein Spiel:** In der Quelle muss `GPOLICE.EXE` liegen. Meldet der Launcher ein
  Installationsprogramm, kann er es nicht auspacken; installiere es einmal und wähle den Installationsordner.
- **Das Spiel verlangt die CD:** Die Musik fehlt. Importiere die CUE-Datei oder einen Ordner, der die Musik enthält.
- **Das Spiel läuft langsam:** „Kanten glätten“ und „Leuchten“ ausschalten, die Sichtweite verringern oder das Fenster verkleinern.
- **Etwas anderes:** Öffne ein [Issue](https://github.com/xen-uistudio/CallistoRedux/issues) und hänge `callistoredux.log` aus
  dem Spielordner an, den der Launcher unter „Spielfassung“ zeigt. Bitte nie Spieldateien anhängen.

---

*G-Police* samt Namen, Marken und der auf diesen Bildern sichtbaren Grafik gehört Psygnosis / Sony Interactive Entertainment oder
den jeweiligen Rechteinhabern. Die Bilder zeigen nur die Bedienung von Callisto Redux und fallen nicht unter dessen Lizenz. Das hier
ist ein inoffizielles Fanprojekt, siehe [Haftungsausschluss](../README.de.md#haftungsausschluss-und-rechte-am-original).
