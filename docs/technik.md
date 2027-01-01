# Technik

Eine EXE, zwei Rollen: der Launcher (Tauri) und, mit `--game`, der Spielprozess. Dieser bildet
GPOLICE.EXE an 0x400000 ab und ersetzt DirectDraw, Direct3D, DirectInput, MCI und Registry durch eigene
Fassungen. Das Spielfenster liegt als Kindfenster im Launcher.

Adressgebundene Verbesserungen gelten nur, wenn `image::known()` die EXE erkennt: die Demo an ihrem
SHA-256, Version 1.19 an Zeitstempel und Größe. Die maßgebliche Tabelle für beide ist `runtime/at.rs`; für eine
weitere Fassung kommt dort eine Spalte dazu.

## Adressen der Demo 1.0 (Watcom: eax, edx, ebx, ecx)

| Adresse | Bedeutung |
| --- | --- |
| 0x463d83 → 0x4480c4 | Menüs des Spiels, kehrt mit gewählter Mission zurück |
| 0x464363 → 0x43d530 | ein Schritt der Simulation |
| 0x4646fb → 0x48a980 | Spieluhr; [0x4f553c] Spielzeit in ms |
| 0x425b58 | HUD; Teile: 0x42a0d4 Schub, 0x42a884 Hülle, 0x42ab8c Kompass, 0x425e9c Radar, 0x42ae28 Waffen, 0x42bdfc Ziel, 0x42c4b8 Höhe |
| 0x4a1464, 0x4a1040 | gesammelte Zeichnungen abschicken, neu beginnen |
| 0x43afd0, 0x43b954 | Pausenmenü: Bedienung, Zeichnung; [0x507ac4] Pause, [0x5091c8] Ende der Mission (2 neu, 13 Menü) |
| 0x43d63c | Steuerung lesen; [0x4e9028] Tabelle der 15 Tasten |
| 0x46634c, 0x487060 | Bildmodus setzen, Kamera |
| [0x508ff8] | Spielerfigur: +0x17b Schub, +0x1f3 Hülle 0 bis 5000 |
| [0x4f3334] | erfasstes Ziel |
| [0x4f35de], [0x4f35df] | Lautstärke Effekte, Musik (0 bis 8) |
| 0x4108c4 | CD öffnen; die Demo ruft es nie auf, sie hat keine CD-Musik |

## Eigenheiten der Version 1.19

- Filme spielt das Spiel selbst (MPEG) in 640x480x32; in 16 Bit stimmen die Farben nicht, darum bieten wir 32 Bit an.
- WM_ACTIVATEAPP(0) bricht Filme ab und wird währenddessen verschluckt.
- Bei WM_ACTIVATEAPP(1) gibt das Spiel Bild, Texturen und CD frei (0x4656d0, 0x46a330) und baut sie erst in der nächsten
  Nachrichtenschleife neu auf; Waffenauswahl und Laden zeichnen vorher weiter und stürzen ab. `window::install` schaltet das ab.
- Wird das Fenster bei offenem eigenen Menü geschlossen, ist beim WM_QUIT schon alles freigegeben: `overlay::run` beendet das Programm dort.
- Die CD-Prüfung vergleicht die Längen der Musikspuren. Die OGG-Dateien passen dazu, fehlende Musik nicht.
- Ohne gespeicherte Einstellungen ist kein Eingabegerät gewählt ([0x5324b8] = 0); wir wählen die Tastatur (0xe0).
- REG_SZ-Werte schreibt das Spiel mit zu kleiner Länge; wie Windows 95 nehmen wir die ganze Zeichenkette.
- GPOLICE.SAV: 15 Plätze zu 61 Byte ab 4; Byte 0x3c zählt die geschafften Missionen, 0 heißt leer.
- [0x53256c] = 1, solange ein Film läuft.

## Eigene Menüs (nur Version 1.19, `menu/front.rs`)

- Das Spiel führt seine Seiten unsichtbar weiter: Aufgabenliste ab [0x52c150], Funktion je Knoten bei +0xc. Daran
  erkennen wir die Seite (0x42ad04 Hauptmenü, 0x437cc8 Laden, 0x436548 Speichern, 0x43b7a0 Training, 0x431408 Beenden,
  0x431b58 zum Hauptmenü, 0x42a364 Besprechung, 0x426df4 Waffen, 0x43018c Auswertung). Abspann und Filme bleiben original.
- Texte lesen wir an 0x425f28 und 0x424ed8 mit. Von seiner Zeichnung bleiben nur die räumlichen Modelle (rhw < 0.9).
- Nach seiner Mausabfrage (Aufruf bei 0x428ca8) setzen wir Zeiger [0x5052e8]/[0x5052ec] und Klick [0x5052f0] auf die
  gewählte Fläche. Mehrschrittiges (Platz, Name, OK) läuft als Liste von `Step` ab.
- Der gewählte Ladeplatz steht in [0x506f6c] als Nummer + 1; den Namen bearbeitet das Spiel im Platz selbst (+0x13).

## Mausflug

`input/pilot.rs` setzt Querlage und Nase der Maschine direkt; das Spiel selbst kennt nur Tasten (an/aus).
`video/smooth.rs` zeichnet Zwischenbilder nach der Spielzeit der letzten drei Schritte.

## Release bauen

Pfade des eigenen Rechners stehen sonst in der EXE: `CARGO_ENCODED_RUSTFLAGS` mit `-Ctarget-feature=+crt-static` und
`--remap-path-prefix=<Benutzer>\.cargo=cargo` setzen (Trenner 0x1f), dann `cargo build --release`.

## Setup-Pakete

`launcher/inno.rs` liest `Setup-1.bin` von Inno Setup: nach 12 Byte Kopf je Datei `zlb\x1a`, ein Byte für das Wörterbuch und ein
LZMA2-Strom, dahinter manchmal ein leerer. Namen und Prüfsummen stehen nur in der Setup.exe; wir erkennen die Dateien der 1.19
deshalb an Größe und CRC-32 (`KNOWN`), GPOLICE.EXE am Inhalt. Mehrere Dateien in einem Strom gehen so nicht.

## Ablage der Spieldaten

Neben der EXE in `gamedata` oder in den Anwendungsdaten unter `spiele`; die Wahl steht in `ablage.txt` in den Anwendungsdaten, wo auch
Fenstergröße und Sprache bleiben. Ohne Wahl gilt `gamedata`, außer die EXE liegt im Temp-Ordner, ihr Ordner ist schreibgeschützt oder
in den Anwendungsdaten gibt es schon Fassungen. Beim Umstellen verschiebt `import::relocate`, über Laufwerke hinweg mit Kopie.

## Prüfen

`CallistoRedux.exe <Spielordner>` startet ohne Launcher. Umgebungsvariablen: `GP_INPUT` (Befehle "ms:befehl a b;…",
siehe `testing.rs`), `GP_SHOT` (Ordner für Bilder), `GP_STATS`, `GP_BATCH` (keine Fragen), `GP_DATA` (Datenordner des
Launchers).

`GP_STATS=1` schreibt alle zwei Sekunden die Bildrate und die Zeiten je Bild ins Protokoll, `GP_STATS=2` dazu jedes Bild
über 30 ms. `GP_CORE` legt den Prozessorkern fest.

## Kanten, Texturen, Leuchten

- Kanten: bis 2200 Punkte Fensterbreite wird doppelt so fein gezeichnet, darüber mit vier Punkten je Bildpunkt in `Gl::multi`. Dessen
  Inhalt kommt erst mit `settle` in die Textur; wer aus `targets` liest, ruft es vorher auf.
- Texturen (`polish::sharpen`): beim Laden auf der Grafikkarte vierfach hochgerechnet (ab 257 Punkten zweifach). Ein Lanczos-Filter über
  4x4 Punkte, längs der Kanten gestreckt, auf die vier nächsten Punkte begrenzt; so läuft in Sammeltexturen nichts ineinander.
- Leuchten (`polish::glow`): vor Cockpit und HUD, einmal je neu begonnenem Bild (`FRESH`). Das Helle in sechs Stufen verkleinert und
  weich wieder zusammengesetzt.
- Gemessen ohne Bremse (Intel Arc, 2323x1451): 201 Bilder je Sekunde mit allem, 354 ohne.

## Bildrate

- Das Spiel liefert bis zu 2500 kleine Dreiecksbündel je Bild. `render::triangles` sammelt sie nur, `flush` schickt sie
  in einem Puffer ab. Wer danach selbst zeichnet, geht über `get`, `stage` oder `quads`; die rufen `flush` vorher auf.
  Wer Zustände umstellt, ruft danach `resume`, sonst glaubt `begin`, es sei noch alles eingestellt.
- Beim Löschen des Bildes rechnen wir nur die eine Farbe um, nicht die ganze Fläche.
- Das Spiel läuft auf einem einzigen Prozessorkern (`game::CORE`). `choose` nimmt einen schnellen; Windows soll uns nicht drosseln,
  obwohl das Fenster in dem des Launchers steckt.
- Eine starke Grafikkarte zu erzwingen (NvOptimusEnablement) machte es auf einem Notebook mit Intel Arc und RTX 4060 langsamer:
  130 statt 165 Bilder. Die Wahl bleibt bei Windows.

## HUD in der Mission

`hud/mod.rs` lässt die Anzeigen des Spiels weiterrechnen, zeichnet sie aber nicht (`hidden!`), und ersetzt sie durch `hud/flight.rs`
(Formen in `hud/shapes.rs`). Mit "HUD: Original" läuft alles unverändert. Adressen Demo / 1.19, alle in `at.rs`:

| Was | Demo | 1.19 |
|---|---|---|
| Radar / Rahmen um Ziele / Fadenkreuz | 0x425e9c / 0x4276fc / 0x42cfcc | 0x44cc50 / 0x44f208 / 0x4556ec |
| Restzeit / Text schreiben | 0x42e1f4 / 0x425538 | 0x456984 / 0x44c164 |
| Radarliste: +0 nächster, +4 Seite, +8 Bits (2: abgetastet), +0xc Gegenstand, +0x10 Zeiger auf Zustand, +0x14 voller Zustand | 0x4f3330 | 0x51dc10 |
| Kamera (Ort bei +0x16) / in die Sicht drehen | 0x514880 / 0x488e8c | 0x541d60 / 0x491b90 |
| Namen der Geräte, 165 Byte je Eintrag | 0x4e926c | 0x500bf4 |
| Ausgang: 4 erfüllt, 5 gescheitert | 0x4ed3c8 | 0x507004 |

Die Rahmenfunktion zählt auch die Zeit beim Abtasten herunter und muss deshalb weiterlaufen. Der Wegpunkt steht im Gehirn der eigenen
Maschine (+0x68): Weg +0x2c, jetziger Punkt +0x30. Liegt er unter einer anderen Kuppel, zeigt das HUD auf den Durchgang dorthin.

### Laser beim Missionsstart

Zwischen 6,4 und 10,5 s Missionszeit (Bit 4 in `FLIGHT+1`) zieht das Spiel vor schwarzem Bild mit einem Laser Kästen um seine Anzeigen
(Demo 0x425640, 1.19 0x44c26c; Tabelle 0x531330, 28 Byte je Kasten: Ort, Maße, Beginn, Dauer, Ende), dazu läuft ein Geräusch (1.19 0x451934).
Mit unserem HUD ist das verborgen. `hud/laser.rs` lässt stattdessen einen Strahl die Formen der neuen Anzeigen abfahren: jeder Teil hat einen
Weg (Kreis, Zeilen, beide Bögen), und jeder Eckpunkt wird sichtbar, sobald der Strahl auf dem Weg an ihm vorbei ist.
Fehlt die Phase, blendet sich das HUD in 0,8 s ein.

### Ziele, Aufgaben und Angreifer

`hud/tasks.rs` liest alle 0,15 s die Ziele und das Missionsskript. Je Ziel ein Bit (0–15 Haupt-, 16–31 Nebenziele):

| Was | Demo | 1.19 |
|---|---|---|
| Griff zu den Texten (`[[[Griff]]+4*i]`; untere zwei Bits gesetzt: ausgelagert) | 0x5075f8 | 0x531fc8 |
| hereinholen / freigeben | 0x4767a8 / 0x476778 | 0x47f898 / 0x47f868 |
| alle / verfügbar / erledigt / verfehlt | 0x5075fc / 0x5077fc / 0x507808 / 0x5077e8 | 0x531fcc / 0x5321b4 / 0x5321b8 / 0x5321ac |
| Missionsskript | 0x507800 | 0x5321e8 |

Skript: +4 Zahl der Ereignisse (u16), +0x10 Zeiger auf sie. Ereignis: +1 Zustand (0 ruht, 1 scharf, 0xfe/0xff ausgelöst), +2 Auslöser
(6 Identify, 8 Wrecked, 10 Destroyed, 19 NotExists), +3 Zahl der Aktionen, +4 Angaben, +8 Aktionen (Art u16, 0xb: Ziel verfehlt).
Die erste Angabe ist ein Akteur oder, mit -1 bei +4, eine Gruppe aus bis zu fünf (ab +8).

- Wartet ein Ereignis auf das Abtasten eines Akteurs, bekommt er einen gelben Rahmen "SCANNEN". Viele Auslöser werden erst in der Nähe
  scharf, deshalb zählen auch ruhende, die noch nie scharf waren. Ist der Auslöser verbraucht, wird der Rahmen grau.
- Wartet eines auf seine Zerstörung: "ZERSTÖREN", oder "SCHÜTZEN", wenn dann ein Ziel verfehlt wäre.
- Angreifer: Jeder Akteur hält bei +0x30, wen er angreift. Steht dort der Akteur des Spielers, ist der Rahmen rot mit Zustandsbalken,
  außerhalb des Bildes ein roter Pfeil am Rand (bis 700 m, höchstens vier).
- Die Demo-Mission führt keine Ziele; dort entsteht der Text aus den Aufgaben im Skript.

## Cockpit

`hud/cockpit.rs` baut das Modell und seine Anzeigen, `video/cabin.rs` zeichnet es. Adressen Demo / 1.19:

| Was | Demo | 1.19 |
|---|---|---|
| Kanzel zeichnen (ecx: Spielzeit) | 0x42885c | 0x4503e0 |
| einziger Aufruf, gleich nach der Welt und nur in der Sicht aus der Kanzel | 0x464595 | 0x458a65 |

- Die Funktion des Spiels läuft weiter, ihre Dreiecke werden verworfen; an derselben Stelle zeichnen wir unseres. Blenden und Pausenmenü liegen so darüber.
- Orte sind in den 480 Zeilen des HUDs angegeben, dazu die Entfernung. Radar, Hülle und Waffe liegen in Fassungen, das Modell entsteht je Bildbreite neu.
  Im Format 4:3 hat in der Mitte nur der Horizont Platz.
- Eigener Rahmen mit Tiefe, 4 Punkte je Bildpunkt (bei doppelter Auflösung keiner extra). Das Bild der Stadt, auf 256x128 verkleinert, dient als Licht und Spiegelung.
- Beim Drehen gibt es bis zu 6 Zeilen nach, Treffer rütteln; `follow` nimmt die Anzeigen darauf mit.
- Neigung und Querlage bei PITCH_HEADING +2 und +4: positiv ist Nase nach unten und Rolle nach links. Diese Winkel springen nur je
  Rechenschritt weiter (etwa 55 mal je Sekunde) und eilen dem Bild bis zu 2 Grad voraus. Alles Gezeigte nimmt deshalb `smooth::attitude`,
  das die Winkel aus der Lage im jetzigen Bild rechnet, und `smooth::time` als Zeit dazu.
- Das Glas auf der Hutze zeigt das erfasste Ziel, sonst den Wegpunkt (`flight::focus`), mit Pfeil in die Richtung.
- `ModernCockpit` wirkt nur mit dem modernen HUD, weil es um dessen Anzeigen gebaut ist.

## Sichtweite

`video/far.rs`. Das Spiel kennt fünf Stufen (`ViewDepth` in GPOLICE.CFG), die weiteste endet bei 195000 Einheiten (390 m). Adressen Demo / 1.19:

| Was | Demo | 1.19 |
|---|---|---|
| Beginn des Nebels / Ende der Sicht, eingestellt | 0x512610 / 0x5125fc | 0x53dfe8 / 0x53dfd4 |
| dasselbe für dieses Bild | 0x512618 / 0x51261c | 0x53dff0 / 0x53dff4 |
| Ende der Sicht für das Weglassen | 0x51487c | 0x541d5c |
| Liste der Kacheln / Anzahl | 0x50cb6c / 0x50cb84 | 0x53602c / 0x536044 |
| Kachel zeichnen / Feld der Ecken | 0x46e1dc / 0x50a1c0 | 0x476228 / 0x533670 |
| Decke und Wände der Kuppel | 0x48af02 | 0x4aa5e2 |

- Die Welt besteht aus Kacheln zu 0x20000. Das Spiel zeichnet sechs oder neun vor der Kamera; wir geben ihm alle im Umkreis von sechs, die fernsten
  zuerst. Was nicht im Bild ist, lässt es selbst weg.
- Sein Feld der Ecken fasst 6x6 Punkte. Wir rechnen die vier Ecken je Kachel und legen sie immer an dieselbe Stelle.
- Über 0x7ffff liefe die Rechnung für die Kuppel (32 Bit) über, deshalb endet die Sicht dort.
- Der Speicher für die Zeichnungen (512 KB) kommt aus dem festen Vorrat des Spiels. Ein größerer von dort nimmt der Demo den Platz für die Töne,
  deshalb liegt unserer außerhalb.
- [0x50a77c] (Verkehr, Verhalten der Gegner) bleibt unverändert: Das Spiel wird dadurch nicht schwerer oder leichter.
