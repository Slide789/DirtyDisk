<div align="center">

<img src="docs/banner/banner-de.png" alt="DirtyDisk: SMART-Zustand für jedes Laufwerk in deinem Windows-PC">

<br>

<a href="https://github.com/Slide789/DirtyDisk/releases/latest"><img src="https://img.shields.io/github/v/release/Slide789/DirtyDisk?style=for-the-badge&labelColor=16140f&color=f2c230&label=version" alt="Neueste Version"></a>
<a href="https://github.com/Slide789/DirtyDisk/releases"><img src="https://img.shields.io/github/downloads/Slide789/DirtyDisk/total?style=for-the-badge&labelColor=16140f&color=ede6d6&label=downloads" alt="Downloads"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-ede6d6?style=for-the-badge&labelColor=16140f" alt="Windows 10 und 11">
<a href="https://github.com/Slide789/DirtyDisk/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Slide789/DirtyDisk/ci.yml?branch=main&style=for-the-badge&labelColor=16140f&label=CI" alt="CI-Status"></a>
<img src="https://img.shields.io/badge/telemetrie-keine-9bc53d?style=for-the-badge&labelColor=16140f" alt="Keine Telemetrie">
<a href="LICENSE"><img src="https://img.shields.io/github/license/Slide789/DirtyDisk?style=for-the-badge&labelColor=16140f&color=ede6d6&label=lizenz" alt="MIT-Lizenz"></a>

<br><br>

<a href="https://github.com/Slide789/DirtyDisk/releases/latest"><img src="https://img.shields.io/badge/%E2%86%93%20Download-f%C3%BCr%20Windows-f2c230?style=for-the-badge&labelColor=16140f" alt="Download für Windows" height="36"></a>

<br><br>

[English](README.md) · **Deutsch**

</div>

DirtyDisk ist eine Windows-App, die die SMART-Daten deiner Festplatten und SSDs ausliest.

Klingt langweilig. Nochmal von vorn.

**Deine Platte führt Tagebuch darüber, wie es ihr geht. DirtyDisk liest es dir vor.**

Jedes Laufwerk zählt mit: defekte Sektoren, Temperatur, Abnutzung und die Fehler, die es heimlich für dich ausgebügelt hat. Keiner schaut nach, bis es eines Tages klackert und die Urlaubsfotos von 2014 weg sind. DirtyDisk schaut alle zehn Minuten nach, sagt dir in normalen Worten, was es gefunden hat, und färbt das Symbol im Infobereich orange, solange noch Zeit für eine Sicherung ist. Dazu defragmentiert es Festplatten, trimmt SSDs und hat einen Hausmeister, der den Fortschrittsbalken fegt.

<div align="center">
<img src="docs/screenshots/overview-de.png" alt="DirtyDisk mit ausgewählter NVMe-SSD">
</div>

<details>
<summary><b>Inhalt</b></summary>

- [Auf einen Blick](#auf-einen-blick)
- [Gesundheit](#gesundheit)
- [Optimieren](#optimieren)
- [Außerdem](#außerdem)
- [Download](#download)
- [Voraussetzungen](#voraussetzungen)
- [Unterstützte Laufwerke](#unterstützte-laufwerke)
- [FAQ](#faq)
- [Kommandozeile](#kommandozeile)
- [Verlauf und Datenschutz](#verlauf-und-datenschutz)
- [Aus dem Quellcode bauen](#aus-dem-quellcode-bauen)
- [Lizenz](#lizenz)

</details>

<p align="center"><img src="docs/readme/divider.svg" alt="" width="100%"></p>

## Auf einen Blick

| Gesundheit | Optimieren | Im Hintergrund |
| :--- | :--- | :--- |
| Liest SMART von NVMe-, SATA- und den meisten USB-Laufwerken und bewertet jedes mit 🟩 Gut, 🟧 Vorsicht oder 🟥 Schlecht, mit Begründung in normalen Worten. | Zeigt eine Blockkarte jeder Partition, lässt Windows Festplatten defragmentieren oder SSDs trimmen und lehnt ab, wenn das Laufwerk schlecht dasteht. | Symbol im Infobereich in der Farbe des schlechtesten Laufwerks, Prüfung alle 10 Minuten, Benachrichtigung, wenn etwas schlechter wird. Komplett offline. |

<p align="center"><img src="docs/readme/divider.svg" alt="" width="100%"></p>

## Gesundheit

- Alle physischen Laufwerke mit Modell, Seriennummer, Firmware, Kapazität, Bus, Übertragungsmodus, unterstützten Funktionen und Laufwerksbuchstaben.
- SMART für NVMe- und SATA-Laufwerke (HDD und SSD), mit einer Erklärung in Klartext neben jedem Wert.
- Eine Bewertung mit Begründung und bei SSDs die Restlebensdauer in Prozent.
- Ein eigener Temperaturhinweis (HDD ab 55 °C, SSD ab 70 °C), der die Bewertung nicht verändert.
- Scans laufen im Hintergrund, das Fenster aktualisiert sich alle 60 Sekunden, solange es sichtbar ist.
- Ein lokaler Verlauf von Temperatur, Abnutzung, Sektorzählern und geschriebenen Daten, mit Diagrammen für 24 Stunden, 7 Tage, 30 Tage oder alles, dazu ein Hinweis, wenn sich seit gestern etwas verändert hat.
- Kurzer und erweiterter Selbsttest mit Fortschritt, Abbruch und dem Testprotokoll des Laufwerks. Du startest ihn per Klick oder planst ihn in den Einstellungen ein (täglich, wöchentlich oder monatlich, zu jeder Uhrzeit, etwa 15:15). Ab Werk ist kein Plan gesetzt.
- Ein Lesetest (etwa 15 Sekunden, nur lesend): Geschwindigkeit am Stück an fünf Stellen vom Anfang bis zum Ende der Platte und Zugriffszeit bei zufälligen 4K-Lesezugriffen. Die Ergebnisse bleiben gespeichert, so siehst du, ob ein Laufwerk mit der Zeit langsamer wird.
- Eine Lebensdauer-Prognose für SSDs: wann die Abnutzung 100 % erreicht und, wenn du die TBW-Angabe einträgst, wann diese erreicht ist.
- Berichte als eigenständige HTML-Seite (druckbar), als JSON oder als Text für Foren, mit maskierten Seriennummern.

| Laufwerk mit schwebenden Sektoren | SSD unter der Schwelle, mit Details |
| --- | --- |
| ![HDD mit Status Vorsicht](docs/screenshots/hdd-caution-de.png) | ![SSD mit Status Schlecht](docs/screenshots/ssd-bad-details-de.png) |

<details>
<summary><b>Mehr Screenshots</b>: Verlauf, Prognose, Selbsttest, Lesetest, Bericht</summary>

| Verlauf der Sektorzähler | Lebensdauer-Prognose |
| --- | --- |
| ![Diagramm umgelagerter und schwebender Sektoren](docs/screenshots/history-sectors-de.png) | ![Prognose für eine NVMe-SSD](docs/screenshots/forecast-de.png) |
| **Selbsttest** | **Lesetest** |
| ![Laufender Kurztest](docs/screenshots/selftest-running-de.png) | ![Lesetest einer Festplatte, die langsamer geworden ist](docs/screenshots/readtest-de.png) |
| **HTML-Bericht** | |
| ![Exportierter HTML-Bericht](docs/screenshots/report-html-de.png) | |

</details>

<p align="center"><img src="docs/readme/divider.svg" alt="" width="100%"></p>

## Optimieren

Der Reiter Optimieren listet die Partitionen des gewählten Laufwerks. Was geht, hängt vom Laufwerk ab:

| Laufwerk | Was DirtyDisk anbietet |
| --- | --- |
| Festplatte (HDD), NTFS | Analyse mit Blockkarte, Defragmentieren, auf Wunsch mit Zusammenfassen des freien Platzes |
| SSD (NVMe oder SATA), NTFS oder ReFS | ReTrim: Windows meldet der SSD die freien Bereiche. SSDs werden nie defragmentiert |
| 🟧 Laufwerk auf VORSICHT | Wie oben, aber erst, wenn du ankreuzt, dass du eine aktuelle Sicherung hast |
| 🟥 Laufwerk auf SCHLECHT | Kein Defragmentieren und kein ReTrim (Festplatten lassen sich noch analysieren). Defragmentieren würde ein sterbendes Laufwerk stark belasten |
| FAT32, exFAT, Partitionen über mehrere Laufwerke, unbekannter Laufwerkstyp | Nichts oder nur die Analyse |

Die Analyse liest, wo die Dateien einer Partition liegen, und zeichnet daraus eine Karte: frei, belegt, fragmentiert und der Systembereich (MFT). Sie zeigt den fragmentierten Anteil, die Zahl der zerstückelten Dateien und Fragmente und die Dateien mit den meisten Teilen. Sie liest nur und dauert meist ein bis drei Minuten.

Das Verschieben übernimmt Windows, mit demselben Optimierer, den auch „Laufwerke defragmentieren und optimieren“ benutzt (`defrag.exe`). DirtyDisk startet ihn, zeigt den Fortschritt und kann abbrechen. Nach dem Defragmentieren analysiert DirtyDisk noch einmal und zeigt vorher und nachher. Es wird immer nur eine Partition auf einmal optimiert, nie während eines Selbst- oder Lesetests und nicht, solange ein Laptop auf Akku läuft. Der PC bleibt so lange wach.

Einen eigenen Zeitplan dafür hat DirtyDisk nicht. Windows optimiert die Laufwerke ohnehin einmal pro Woche; der Reiter zeigt, ob das eingeschaltet ist.

| Festplatte nach der Analyse | Nach dem Defragmentieren |
| --- | --- |
| ![Blockkarte einer fragmentierten Festplatte](docs/screenshots/optimize-hdd-de.png) | ![Blockkarte nach dem Defragmentieren](docs/screenshots/optimize-done-de.png) |

<details>
<summary><b>Screenshot SSD</b></summary>

![SSD mit ReTrim](docs/screenshots/optimize-ssd-en.png)

</details>

<p align="center"><img src="docs/readme/divider.svg" alt="" width="100%"></p>

## Außerdem

- Ein Symbol im Infobereich in der Farbe des schlechtesten Laufwerks, Prüfung im Hintergrund alle 10 Minuten (einstellbar) und Benachrichtigungen, wenn sich ein Zustand verschlechtert, neue defekte Sektoren auftauchen, eine Platte zu heiß wird oder eine Optimierung fertig ist.
- Auf Wunsch Start mit Windows, direkt in den Infobereich.
- `dirtydisk-cli.exe` für Skripte und die Kommandozeile, auch mit `optimize`.
- USB-Laufwerke hinter einer SAT-Bridge. NVMe-Gehäuse mit ASMedia- oder Realtek-Bridge lassen sich in den Einstellungen einschalten (experimentell).
- Export der Rohdaten als JSON für Fehlerberichte, auf Wunsch mit maskierten Seriennummern.
- Deutsch und Englisch, automatisch nach der Windows-Sprache und in den Einstellungen umschaltbar.

## Download

<a href="https://github.com/Slide789/DirtyDisk/releases/latest"><img src="https://img.shields.io/badge/%E2%86%93%20Download-neueste%20Version-f2c230?style=for-the-badge&labelColor=16140f" alt="Neueste Version herunterladen"></a>

| Datei | Was es ist |
| --- | --- |
| `DirtyDisk_<Version>_x64-setup.exe` | Installer, die übliche Wahl |
| `DirtyDisk_<Version>_portable.exe` | Portabel, läuft ohne Installation |
| `dirtydisk-cli.exe` | Kommandozeilen-Tool |
| `SHA256SUMS.txt` | Prüfsummen der Dateien oben |

Der Gesundheitsteil ist ab 0.4.5 auf echter Hardware getestet. Der Reiter Optimieren ist neu in 1.0 und bisher nur in der CI und mit simulierten Laufwerken getestet.

Die Dateien sind nicht signiert, deshalb kann Windows SmartScreen beim ersten Start warnen. Klicke auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“.

## Voraussetzungen

- Windows 10 oder 11, 64 Bit (x64)
- Microsoft Edge WebView2 Runtime. Windows 11 bringt sie mit, unter Windows 10 richtet der Installer sie bei Bedarf ein. Die portable Exe braucht sie schon installiert.
- Administratorrechte (siehe FAQ)

## Unterstützte Laufwerke

| Laufwerk | SMART |
| :--- | :--- |
| NVMe-SSDs am Windows-NVMe-Treiber | ✅ Identify-Daten und SMART/Health-Log |
| SATA-HDDs und -SSDs am AHCI-Controller | ✅ ATA-Pass-Through, die älteren SMART-IOCTLs als Rückfallebene |
| USB-Laufwerke mit SAT-Bridge (die meisten SATA-Gehäuse und Docks) | ✅ SAT ATA PASS-THROUGH 16, danach 12 |
| USB-NVMe-Gehäuse mit ASMedia ASM2362/2364 oder Realtek RTL9210/9220/9221 | 🧪 Experimentell, standardmäßig aus (Einstellungen) |
| USB-NVMe-Gehäuse mit JMicron-Bridge, USB-Sticks | ❌ Wird als „liefert keine SMART-Daten“ angezeigt |
| Hardware-RAID, Intel RST im RAID-Modus, Adapter ohne Durchreichung | ❌ Wird als „liefert keine SMART-Daten“ angezeigt |
| Virtuelle Laufwerke und Speicherplätze | ❌ Wird als „liefert keine SMART-Daten“ angezeigt |
| Disketten | 💾 Bei allem Respekt: nein |

Das Attribut 241 („geschriebene Daten“) hat bei SATA-Laufwerken je nach Hersteller eine andere Einheit. DirtyDisk rechnet nur bei Herstellern um, deren Einheit bekannt ist, und zeigt sonst die rohe Zahl.

<p align="center"><img src="docs/readme/divider.svg" alt="" width="100%"></p>

## FAQ

<details>
<summary><b>Warum braucht DirtyDisk Administratorrechte?</b></summary>

Windows lässt ATA- und NVMe-Befehle an ein Laufwerk und das Lesen der Belegung einer Partition nur von Programmen mit Administratorrechten zu. Ohne diese Rechte funktionieren weder die SMART-Werte noch die Analyse. Die App fragt beim Start danach.

</details>

<details>
<summary><b>Was bedeuten die Statusstufen?</b></summary>

- 🟩 Gut: keine Warnzeichen.
- 🟧 Vorsicht: Das Laufwerk hat umgelagerte, schwebende oder nicht korrigierbare Sektoren, hat unkorrigierbare Fehler gemeldet, hat NVMe-Medienfehler oder hat 90 % oder mehr seiner angegebenen Haltbarkeit verbraucht. Daten sichern und das Laufwerk im Auge behalten.
- 🟥 Schlecht: Das Laufwerk meldet selbst einen Ausfall, ein Attribut liegt auf oder unter der Herstellerschwelle, oder eine NVMe-SSD hat keine Reserveblöcke mehr. Daten sofort sichern und das Laufwerk ersetzen.
- ⬜ Keine Daten: Das Laufwerk oder sein Controller liefert keine SMART-Daten.

Den Prozentwert gibt es nur bei SSDs: 100 minus die Abnutzung, die das Laufwerk meldet.

</details>

<details>
<summary><b>Schreibt DirtyDisk etwas auf meine Laufwerke?</b></summary>

DirtyDisk selbst schickt nur lesende Befehle an die Laufwerke. Jeder Befehl läuft durch eine Positivliste in `dirtydisk-core`, bevor er ein Gerät erreicht. Auch der Lesetest und die Analyse im Reiter Optimieren lesen nur.

Zwei Dinge verändern etwas, und beide nur, wenn du dafür klickst:

- Ein Selbsttest (oder ein Plan, den du dafür festlegst). Er verändert keine Daten: Das Laufwerk liest seine eigene Oberfläche und trägt das Ergebnis in sein Protokoll ein.
- Defragmentieren oder ReTrim im Reiter Optimieren. Dabei verschiebt Windows Dateien oder meldet der SSD die freien Bereiche. DirtyDisk selbst verschiebt keine Daten.

</details>

<details>
<summary><b>Soll ich meine SSD defragmentieren?</b></summary>

Nein, und DirtyDisk bietet es auch nicht an. Fragmentierung bremst eine SSD kaum, und Dateien zu verschieben nutzt sie nur ab. Für SSDs gibt es ReTrim, das Windows auch selbst einmal pro Woche ausführt.

</details>

<details>
<summary><b>Kann ich das Defragmentieren gefahrlos abbrechen?</b></summary>

Ja. Windows verschiebt eine Datei nach der anderen und schaltet erst um, wenn die Kopie fertig ist. Brichst du ab, bleiben die schon verschobenen Dateien an ihrem neuen Platz und der Rest, wo er war.

</details>

<details>
<summary><b>Wie funktioniert der Start mit Windows?</b></summary>

DirtyDisk legt in der Windows-Aufgabenplanung eine Aufgabe „DirtyDisk Autostart“ an. Sie läuft bei deiner Anmeldung mit höchsten Rechten, deshalb kommt keine Rückfrage zu Administratorrechten, und startet die App im Infobereich. Wer die Option abschaltet, löscht die Aufgabe wieder.

</details>

<details>
<summary><b>Warum kommt keine Benachrichtigung zu Problemen, die schon vorher da waren?</b></summary>

Die erste Prüfung nach dem Start hält nur den aktuellen Stand fest. Benachrichtigungen gibt es für Veränderungen danach, damit ein alter schwebender Sektor nicht bei jeder Anmeldung aufpoppt. Das Fenster zeigt immer den vollständigen Zustand.

</details>

<details>
<summary><b>Wer ist der Mann mit dem Besen?</b></summary>

Der Hausmeister. Er fegt den Fortschrittsbalken, während ein Selbsttest läuft. Angeklickt wird er nicht so gern.

</details>

## Kommandozeile

`dirtydisk-cli.exe` liest dieselben Daten wie die App. Es braucht eine Eingabeaufforderung mit Administratorrechten. Fehlen die Rechte, sagt es das und endet mit Code 3.

```
dirtydisk-cli list                      alle Laufwerke mit Status
dirtydisk-cli info 0                    Details und SMART-Werte von Laufwerk 0
dirtydisk-cli health                    kurzer Zustand aller Laufwerke
dirtydisk-cli health --json             dasselbe als JSON

dirtydisk-cli optimize                  Partitionen und was sich damit machen lässt
dirtydisk-cli optimize D: --analyze     D: analysieren (nur lesend)
dirtydisk-cli optimize D: --defrag      D: defragmentieren (Festplatten)
dirtydisk-cli optimize D: --consolidate defragmentieren und freien Platz zusammenfassen
dirtydisk-cli optimize C: --retrim      ReTrim auf C: (SSDs)
```

Optionen: `--json`, `--serial` (Seriennummern zeigen, sonst maskiert), `--lang de|en`, `--demo`. Bei `optimize` auf einem Laufwerk mit VORSICHT bestätigst du mit `--yes`, dass du eine Sicherung hast. Strg+C bricht eine laufende Optimierung ab.

Exit-Codes bei `list`, `info` und `health`: 0 gut, 1 Vorsicht, 2 schlecht, 3 Fehler oder fehlende Administratorrechte. Ein Laufwerk ohne SMART-Daten zählt als gut. So lässt sich eine geplante Prüfung einfach bauen:

```
dirtydisk-cli health
if %errorlevel% geq 1 echo Laufwerke pruefen!
```

Exit-Codes bei `optimize`: 0 fertig, 3 Fehler, 4 abgelehnt (Zustand, Dateisystem, fehlendes `--yes`), 5 abgebrochen.

## Verlauf und Datenschutz

DirtyDisk sammelt keine Telemetrie und sendet keine Daten über deine Laufwerke. Die einzige Netzwerkanfrage ist die Update-Suche: Einmal am Tag fragt es bei GitHub die `latest.json` der neuesten Version ab (abschaltbar unter Einstellungen → Updates). Installiert wird ein Update nur nach deinem Klick und nur, wenn die Signatur des Installers zum eingebauten Schlüssel passt ([Details](docs/updates.md)). Die Einstellungen liegen in `%APPDATA%\DirtyDisk\settings.json`.

Den Verlauf speichert DirtyDisk in `%LOCALAPPDATA%\DirtyDisk\history.db` (SQLite): SMART-Werte (bei jeder Änderung, sonst höchstens einmal pro Stunde, solange die App läuft), Lesetests sowie die Analysen und Optimierungen jeder Partition. Wer neu anfangen will, löscht die Datei.

## Aus dem Quellcode bauen

<details>
<summary><b>Bauen, testen und Aufbau des Projekts</b></summary>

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

Die Oberfläche läuft auch im normalen Browser mit Demo-Daten. So entstehen die Screenshots. Mit `?fast` in der Adresse laufen die simulierten Optimierungen schneller.

```
npm run dev                # http://localhost:5173
npm run build && npm run screenshots
```

Aufbau:

- `crates/dirtydisk-core`: Parser (ATA IDENTIFY, SMART-Daten und -Schwellen, Gerätestatistik, NVMe Identify und Health-Log), Attributtabelle, Bewertung, die Regeln, was optimiert werden darf, die Blockkarte und der Parser für den Fortschritt des Optimierers. Kein Windows-Code.
- `crates/dirtydisk-win`: der Trait `DiskBackend`, das Windows-Backend (IOCTLs, Belegung und Dateistücke der Partition, `defrag.exe`) und das Demo-Backend.
- `crates/dirtydisk-cli`: das Kommandozeilen-Tool.
- `src-tauri`: die Desktop-App (Infobereich, Überwachung, Autostart, Benachrichtigungen, geplante Selbsttests).
- `src`: das Svelte-Frontend mit den Übersetzungen `de.json` und `en.json`.
- `fixtures`: Rohdaten-Exporte für die Tests.
- `scripts`: Icons, das Hausmeister-Sprite und die Bilder dieser README zeichnen die Python-Skripte hier.

</details>

## Lizenz

MIT, siehe [LICENSE](LICENSE). Die mitgelieferten Schriften Chakra Petch und JetBrains Mono stehen unter der SIL Open Font License 1.1, die Lucide-Icons unter der ISC-Lizenz. Die Lizenztexte liegen in [licenses](licenses).

<br>

<div align="center">

<img src="docs/readme/sweep.gif" alt="Der DirtyDisk-Hausmeister fegt einen Fortschrittsbalken sauber">

<sub>Eine sterbende Platte rechtzeitig erwischt? Ein ⭐ freut den Hausmeister. Einen Fehler gefunden? <a href="https://github.com/Slide789/DirtyDisk/issues/new/choose">Issue aufmachen</a> und den JSON-Export anhängen.</sub>

</div>
