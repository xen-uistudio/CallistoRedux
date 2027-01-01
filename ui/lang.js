'use strict';
// Die Sprache der Oberfläche: Deutsch steht in index.html und main.js, Englisch hier. Was aus dem
// Programm kommt (Tasten, Fehler, Fassungen), übersetzt src/lang.rs.
const ENGLISH = {
  'Start': 'Home', 'Einstellungen': 'Settings', 'Steuerung': 'Controls', 'Spielen': 'Play', 'Bereiche': 'Sections', 'Sprache': 'Language', 'Spielweise': 'Way to play',
  'Verbessert': 'Enhanced', 'Breitbild, flüssig, neues HUD': 'Widescreen, smooth, new HUD', 'Wie 1997': 'Like 1997', 'So original wie möglich': 'As original as possible',
  'Spielfassung': 'Game version', 'Spieldaten importieren': 'Import game data', 'Import': 'Import',
  'Vorhandenen Ordner ohne Import benutzen': 'Use an existing folder without importing',
  'Von der CD, aus einem CD-Abbild (ISO, BIN/CUE), einer ZIP oder einem Ordner. Mit der CUE-Datei kommt auch die Musik mit. Du kannst die Datei auch hierher ziehen.': 'From the CD, a CD image (ISO, BIN/CUE), a ZIP or a folder. Choosing the CUE file brings the music along. You can also drop the file here.',
  'Speicherort': 'Location', 'Neben dem Programm': 'Next to the program', 'Anwendungsdaten': 'Application data', 'Spieldaten ziehen um': 'Moving game data',
  'Importierte Fassungen ziehen beim Umstellen mit um.': 'Imported versions move along when you change this.',
  'Datei wählen': 'Choose file', 'CD oder Ordner wählen': 'Choose CD or folder',
  '„Wie 1997“ ist gewählt: Die ausgegrauten Punkte wirken dann nicht.': '“Like 1997” is selected: the greyed-out items have no effect.',
  'Bild': 'Picture', 'Grafik': 'Graphics', 'Oberfläche und Maus': 'Interface and mouse', 'Lautstärke': 'Volume',
  'Helligkeit': 'Brightness', 'Mausempfindlichkeit': 'Mouse sensitivity', 'Soundeffekte': 'Sound effects', 'Musik': 'Music',
  'Modernes HUD': 'Modern HUD', 'Modernes Cockpit': 'Modern cockpit', 'Moderne Menüs': 'Modern menus', 'Mit der Maus fliegen': 'Fly with the mouse', 'Maus senkrecht umkehren': 'Invert mouse vertically',
  'Flüssige Bewegung': 'Smooth motion', 'Texturen glätten': 'Smooth textures', 'Kanten glätten': 'Smooth edges', 'Texturen schärfen': 'Sharpen textures', 'Leuchten': 'Glow',
  'Sichtweite': 'View distance', 'Weit': 'Far', 'Sehr weit': 'Very far', 'Maximal': 'Maximum',
  'Bildformat': 'Picture format', 'Bilder je Sekunde': 'Frames per second', 'Wie der Bildschirm': 'Same as the display',
  'Standardbelegung': 'Default keys', 'Standardbelegung geladen.': 'Default keys loaded.', 'Fliegen': 'Flying', 'Waffen und Ziel': 'Weapons and targeting', 'Weiteres': 'Other', 'Gamepad': 'Gamepad',
  'Linker Stick lenkt, RT und LT geben Schub, RB oder A feuert, LB ist die Luftbremse, B erfasst das Ziel, X wechselt die Waffe, Y die Ansicht, Steuerkreuz oder rechter Stick steigt und sinkt, Start ist das Pausenmenü.': 'Left stick steers, RT and LT control thrust, RB or A fires, LB is the air brake, B locks the target, X changes weapon, Y the view, D-pad or right stick climbs and descends, Start opens the pause menu.',
  'Klick ändert eine Taste, Rechtsklick löscht sie.': 'Click changes a key, right-click clears it.',
  'Drücken …': 'Press …', 'Taste, Maustaste oder Mausrad betätigen, Esc bricht ab.': 'Use a key, mouse button or the wheel, Esc cancels.', 'Taste': 'Key', 'zweite Taste': 'second key',
  'Noch keine Spieldaten vorhanden': 'No game data yet', 'Bereit zum Abheben': 'Ready for take-off', 'Spieldaten fehlen noch': 'Game data missing', 'Import läuft': 'Importing',
  'Spiel wird gestartet …': 'Starting the game …', 'Loslassen, um die Spieldaten zu importieren': 'Drop to import the game data',
};
let language = 'de';
const tr = text => language === 'en' ? ENGLISH[text] ?? text : text;

// die festen Texte der Seite mit ihrem deutschen Wortlaut
const FIXED = [];
for (const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_ALL); walk.nextNode();) {
  const n = walk.currentNode;
  if (n.nodeType === Node.TEXT_NODE && ENGLISH[n.data.trim()]) { const text = n.data.trim(); FIXED.push(() => { n.data = tr(text); }); }
  if (n.ariaLabel && ENGLISH[n.ariaLabel]) { const text = n.ariaLabel; FIXED.push(() => { n.ariaLabel = tr(text); }); }
}
function speak(code) {
  language = code;
  document.documentElement.lang = code;
  for (const f of FIXED) f();
}
