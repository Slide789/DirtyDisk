![DirtyDisk: SMART-Zustand für jedes Laufwerk in deinem Windows-PC](docs/banner/banner-de.png)

# DirtyDisk

[English](README.md)

DirtyDisk zeigt den Zustand der Festplatten und SSDs in einem Windows-PC. Es liest die SMART-Daten, die die Laufwerke über sich selbst führen, bewertet jedes Laufwerk mit Gut, Vorsicht oder Schlecht und erklärt in normalen Worten, warum.

![DirtyDisk mit ausgewählter NVMe-SSD](docs/screenshots/overview-de.png)

## Funktionen

- Alle physischen Laufwerke mit Modell, Seriennummer, Firmware, Kapazität, Bus, Übertragungsmodus, unterstützten Funktionen und Laufwerksbuchstaben.
- SMART für NVMe- und SATA-Laufwerke (HDD und SSD), mit einer Erklärung in Klartext neben jedem Wert.
- Eine Bewertung mit Begründung und bei SSDs die Restlebensdauer in Prozent.
- Ein eigener Temperaturhinweis (HDD ab 55 °C, SSD ab 70 °C), der die Bewertung nicht verändert.
- Scans laufen im Hintergrund, das Fenster aktualisiert sich alle 60 Sekunden, solange es sichtbar ist.
- Ein lokaler Verlauf von Temperatur, Abnutzung, Sektorzählern und geschriebenen Daten, mit Diagrammen für 24 Stunden, 7 Tage, 30 Tage oder alles.
- Hinweise, wenn sich seit gestern etwas verändert hat, etwa neue schwebende Sektoren.
- Ein Symbol im Infobereich in der Farbe des schlechtesten Laufwerks, Prüfung im Hintergrund alle 10 Minuten (einstellbar) und Benachrichtigungen, wenn sich ein Zustand verschlechtert, neue defekte Sektoren auftauchen oder eine Platte zu heiß wird.
- Auf Wunsch Start mit Windows, direkt in den Infobereich.
- Kurzer und erweiterter Selbsttest mit Fortschritt, Abbruch und dem Testprotokoll des Laufwerks, per Klick oder nach einem Plan, den du selbst festlegst (ab Werk aus).
- Ein Lesetest (etwa 15 Sekunden, nur lesend): Geschwindigkeit am Stück an fünf Stellen vom Anfang bis zum Ende der Platte und Zugriffszeit bei zufälligen 4K-Lesezugriffen. Die Ergebnisse bleiben gespeichert, so siehst du, ob ein Laufwerk mit der Zeit langsamer wird.
- Eine Lebensdauer-Prognose für SSDs aus dem Verlauf: wann die Abnutzung 100 % erreicht und, wenn du die TBW-Angabe einträgst, wann diese erreicht ist.
- Berichte als eigenständige HTML-Seite (druckbar), als JSON oder als Text für Foren, mit maskierten Seriennummern.
- `dirtydisk-cli.exe` für Skripte und die Kommandozeile.
- USB-Laufwerke hinter einer SAT-Bridge. NVMe-Gehäuse mit ASMedia- oder Realtek-Bridge lassen sich in den Einstellungen einschalten (experimentell).
- Export der Rohdaten als JSON, auf Wunsch mit maskierten Seriennummern, für Fehlerberichte.
- Deutsch und Englisch, automatisch nach der Windows-Sprache und in den Einstellungen umschaltbar.

| Laufwerk mit schwebenden Sektoren | SSD unter der Schwelle, mit Details |
| --- | --- |
| ![HDD mit Status Vorsicht](docs/screenshots/hdd-caution-de.png) | ![SSD mit Status Schlecht](docs/screenshots/ssd-bad-details-de.png) |
| **Verlauf der Sektorzähler** | **Lebensdauer-Prognose** |
| ![Diagramm umgelagerter und schwebender Sektoren](docs/screenshots/history-sectors-de.png) | ![Prognose für eine NVMe-SSD](docs/screenshots/forecast-de.png) |
| **Selbsttest** | **HTML-Bericht** |
| ![Laufender Kurztest](docs/screenshots/selftest-running-de.png) | ![Exportierter HTML-Bericht](docs/screenshots/report-html-de.png) |
| **Lesetest** | |
| ![Lesetest einer Festplatte, die langsamer geworden ist](docs/screenshots/readtest-de.png) | |

## Download

Den Installer (`DirtyDisk_<version>_x64-setup.exe`), die portable exe oder das Kommandozeilen-Tool (`dirtydisk-cli.exe`) gibt es auf der [Release-Seite](https://github.com/Slide789/DirtyDisk/releases). Die Prüfsummen stehen in `SHA256SUMS.txt`.

Ab Version 0.4.5 sind die Releases auf echter Hardware getestet. Ältere Versionen wurden nur in der CI mit synthetischen Daten getestet.

Die Dateien sind nicht signiert. Beim ersten Start kann deshalb Windows SmartScreen warnen. Dann auf „Weitere Informationen“ und danach auf „Trotzdem ausführen“ klicken.

## Voraussetzungen

- Windows 10 oder 11, 64 Bit (x64)
- Microsoft Edge WebView2 Runtime. Windows 11 bringt sie mit, unter Windows 10 installiert der Installer sie bei Bedarf nach. Die portable exe setzt sie voraus.
- Administratorrechte (siehe FAQ)

## Unterstützte Laufwerke und Grenzen

| Laufwerk | Stand |
| --- | --- |
| NVMe-SSDs am Windows-NVMe-Treiber | Unterstützt (Identify-Daten und SMART/Health-Log) |
| SATA-HDDs und -SSDs am AHCI-Controller | Unterstützt (ATA-Pass-Through, die älteren SMART-IOCTLs als Rückfallebene) |
| USB-Laufwerke mit SAT-Bridge (die meisten SATA-Gehäuse und Docks) | Unterstützt (SAT ATA PASS-THROUGH 16, danach 12) |
| USB-NVMe-Gehäuse mit ASMedia ASM2362/2364 oder Realtek RTL9210/9220/9221 | Experimentell, standardmäßig aus (Einstellungen) |
| USB-NVMe-Gehäuse mit JMicron-Bridge, USB-Sticks | Wird als „liefert keine SMART-Daten“ angezeigt |
| Hardware-RAID, Intel RST im RAID-Modus, Adapter ohne Durchreichung | Wird als „liefert keine SMART-Daten“ angezeigt |
| Virtuelle Laufwerke und Speicherplätze | Wird als „liefert keine SMART-Daten“ angezeigt |

Das Attribut 241 („geschriebene Daten“) hat bei SATA-Laufwerken je nach Hersteller eine andere Einheit. DirtyDisk rechnet nur bei Herstellern um, deren Einheit bekannt ist, und zeigt sonst die rohe Zahl.

DirtyDisk schickt nur lesende Befehle an die Laufwerke. Jeder Befehl läuft durch eine Positivliste in `dirtydisk-core`, bevor er ein Gerät erreicht.

## FAQ

### Warum braucht DirtyDisk Administratorrechte?

Windows lässt ATA- und NVMe-Befehle an ein Laufwerk nur von Programmen mit Administratorrechten zu. Ohne diese Rechte lassen sich die SMART-Werte nicht lesen. Die App fragt beim Start danach.

### Was bedeuten die Statusstufen?

- Gut: keine Warnzeichen.
- Vorsicht: Das Laufwerk hat umgelagerte, schwebende oder nicht korrigierbare Sektoren, hat unkorrigierbare Fehler gemeldet, hat NVMe-Medienfehler oder hat 90 % oder mehr seiner angegebenen Haltbarkeit verbraucht. Daten sichern und das Laufwerk im Auge behalten.
- Schlecht: Das Laufwerk meldet selbst einen Ausfall, ein Attribut liegt auf oder unter der Herstellerschwelle, oder eine NVMe-SSD hat keine Reserveblöcke mehr. Daten sofort sichern und das Laufwerk ersetzen.
- Keine Daten: Das Laufwerk oder sein Controller liefert keine SMART-Daten.

Den Prozentwert gibt es nur bei SSDs: 100 minus die Abnutzung, die das Laufwerk meldet.

### Schreibt DirtyDisk etwas auf meine Laufwerke?

Nein. Es schickt nur lesende Befehle. Einzige Ausnahme ist der Selbsttest, und auch der nur, wenn du ihn anklickst oder in den Einstellungen einplanst. Ein Selbsttest verändert keine Daten: Das Laufwerk liest seine eigene Oberfläche und trägt das Ergebnis in sein Protokoll ein.

Auch der Lesetest liest nur. Er öffnet das Laufwerk ausschließlich mit Lesezugriff, Windows selbst würde also jeden Schreibversuch darüber ablehnen.

### Wie funktioniert der Start mit Windows?

DirtyDisk legt in der Windows-Aufgabenplanung eine Aufgabe „DirtyDisk Autostart“ an. Sie läuft bei deiner Anmeldung mit höchsten Rechten, deshalb kommt keine Rückfrage zu Administratorrechten, und startet die App im Infobereich. Wer die Option abschaltet, löscht die Aufgabe wieder.

### Warum kommt keine Benachrichtigung zu Problemen, die schon vorher da waren?

Die erste Prüfung nach dem Start hält nur den aktuellen Stand fest. Benachrichtigungen gibt es für Veränderungen danach, damit ein alter schwebender Sektor nicht bei jeder Anmeldung aufpoppt. Das Fenster zeigt immer den vollständigen Zustand.

## Verlauf

DirtyDisk speichert den Verlauf in `%LOCALAPPDATA%\DirtyDisk\history.db` (SQLite). Ändert sich ein SMART-Wert, kommt ein Messpunkt dazu, sonst höchstens einer pro Stunde, solange die App läuft. Wer neu anfangen will, löscht die Datei.

## Kommandozeile

`dirtydisk-cli.exe` liest dieselben Daten wie die App. Es braucht eine Eingabeaufforderung mit Administratorrechten. Fehlen die Rechte, sagt es das und endet mit Code 3.

```
dirtydisk-cli list              alle Laufwerke mit Status
dirtydisk-cli info 0            Details und SMART-Werte von Laufwerk 0
dirtydisk-cli health            kurzer Zustand aller Laufwerke
dirtydisk-cli health --json     dasselbe als JSON
```

Optionen: `--json`, `--serial` (Seriennummern zeigen, sonst maskiert), `--lang de|en`, `--demo`.

Exit-Codes: 0 gut, 1 Vorsicht, 2 schlecht, 3 Fehler oder fehlende Administratorrechte. Ein Laufwerk ohne SMART-Daten zählt als gut. So lässt sich eine geplante Prüfung einfach bauen:

```
dirtydisk-cli health
if %errorlevel% geq 1 echo Laufwerke pruefen!
```

## Datenschutz

DirtyDisk sammelt keine Telemetrie und sendet keine Daten über deine Laufwerke. Die einzige Netzwerkanfrage ist die Update-Suche: Einmal am Tag fragt es bei GitHub die `latest.json` der neuesten Version ab (abschaltbar unter Einstellungen → Updates). Installiert wird ein Update nur nach deinem Klick und nur, wenn die Signatur des Installers zum eingebauten Schlüssel passt ([Details](docs/updates.md)). Die Einstellungen liegen in `%APPDATA%\DirtyDisk\settings.json`.

## Aus dem Quellcode bauen

Nötig sind Rust (stable), Node.js 22 und unter Windows die [Tauri-Voraussetzungen](https://tauri.app/start/prerequisites/).

```
npm ci
npm run tauri dev          # App mit echtem Windows-Backend
npm run tauri dev -- -- --demo   # App mit Demo-Laufwerken
npm run tauri build        # Installer in target/release/bundle/nsis
```

Die Auswertung ist plattformunabhängig und auf jedem Betriebssystem testbar:

```
cargo test -p dirtydisk-core -p dirtydisk-win -p dirtydisk-cli --features dirtydisk-core/history
```

Die Oberfläche läuft auch im normalen Browser mit Demo-Daten. So entstehen die Screenshots:

```
npm run dev                # http://localhost:5173
npm run build && npm run screenshots
```

## Aufbau

- `crates/dirtydisk-core`: Parser (ATA IDENTIFY, SMART-Daten und -Schwellen, Gerätestatistik, NVMe Identify und Health-Log), Attributtabelle, Bewertung. Kein Windows-Code.
- `crates/dirtydisk-win`: der Trait `DiskBackend`, das Windows-Backend mit IOCTLs und das Demo-Backend.
- `crates/dirtydisk-cli`: das Kommandozeilen-Tool.
- `src-tauri`: die Desktop-App (Infobereich, Überwachung, Autostart, Benachrichtigungen).
- `src`: das Svelte-Frontend mit den Übersetzungen `de.json` und `en.json`.
- `fixtures`: Rohdaten-Exporte für die Tests.

## Lizenz

MIT, siehe [LICENSE](LICENSE). Die mitgelieferten Schriften Chakra Petch und JetBrains Mono stehen unter der SIL Open Font License 1.1, die Lucide-Icons unter der ISC-Lizenz. Die Lizenztexte liegen in [licenses](licenses).
