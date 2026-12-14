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
- Export der Rohdaten als JSON, auf Wunsch mit maskierten Seriennummern, für Fehlerberichte.
- Deutsch und Englisch, automatisch nach der Windows-Sprache und in den Einstellungen umschaltbar.

| Laufwerk mit schwebenden Sektoren | SSD unter der Schwelle, mit Details |
| --- | --- |
| ![HDD mit Status Vorsicht](docs/screenshots/hdd-caution-de.png) | ![SSD mit Status Schlecht](docs/screenshots/ssd-bad-details-de.png) |

## Download

Den Installer (`DirtyDisk_<version>_x64-setup.exe`) oder die portable exe gibt es auf der [Release-Seite](https://github.com/Slide789/DirtyDisk/releases). Die Prüfsummen stehen in `SHA256SUMS.txt`.

Alle Releases sind als Pre-Release markiert, bis sie auf echter Hardware getestet sind.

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
| USB-Laufwerke mit SAT-Bridge | Kommt mit 0.2 |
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

## Datenschutz

DirtyDisk arbeitet komplett offline. Es baut keine Netzwerkverbindungen auf, sammelt keine Telemetrie und sucht nicht nach Updates. Die Einstellungen liegen in `%APPDATA%\DirtyDisk\settings.json`.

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
cargo test -p dirtydisk-core -p dirtydisk-win
```

Die Oberfläche läuft auch im normalen Browser mit Demo-Daten. So entstehen die Screenshots:

```
npm run dev                # http://localhost:5173
npm run build && npm run screenshots
```

## Aufbau

- `crates/dirtydisk-core`: Parser (ATA IDENTIFY, SMART-Daten und -Schwellen, Gerätestatistik, NVMe Identify und Health-Log), Attributtabelle, Bewertung. Kein Windows-Code.
- `crates/dirtydisk-win`: der Trait `DiskBackend`, das Windows-Backend mit IOCTLs und das Demo-Backend.
- `src-tauri`: die Desktop-App.
- `src`: das Svelte-Frontend mit den Übersetzungen `de.json` und `en.json`.
- `fixtures`: Rohdaten-Exporte für die Tests.

## Lizenz

MIT, siehe [LICENSE](LICENSE). Die mitgelieferten Schriften Chakra Petch und JetBrains Mono stehen unter der SIL Open Font License 1.1, die Lucide-Icons unter der ISC-Lizenz. Die Lizenztexte liegen in [licenses](licenses).
