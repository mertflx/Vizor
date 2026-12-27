<p align="right"><b>English</b> · <a href="README.tr.md">Türkçe</a></p>

<p align="center"><img src="docs/en/vizor.webp" width="100%" alt="Vizor: select an area, mark it up, hide personal data, copy the text"></p>

<h1 align="center">Vizor</h1>
<p align="center">A screenshot tool for Windows: select, mark up, measure, hide private details, read text.<br>
One 3.1 MB file, written in Rust. Nothing else to install.</p>

<p align="center"><a href="https://github.com/mertflx/Vizor/releases/latest"><b>Download for Windows</b></a></p>

*The app's interface is Turkish.*

## What it does

<table>
<tr>
<td width="50%"><img src="docs/en/pencere.webp" width="100%" alt="The window under the cursor is highlighted and captured with a click"><br><b>A window in one click.</b> Drag to capture an area, click to capture the window under the cursor.</td>
<td width="50%"><img src="docs/en/ekranlar.webp" width="100%" alt="A selection that starts on one monitor and ends on another"><br><b>Several monitors.</b> All are captured at the same moment and in their own pixels, even when their scaling differs.</td>
</tr>
<tr>
<td><img src="docs/en/kaydirma.webp" width="100%" alt="A scrolling page becomes one tall image"><br><b>Scrolling capture.</b> Select the area; Vizor scrolls and stitches the parts. You can also scroll by hand.</td>
<td><img src="docs/en/kesme.webp" width="100%" alt="An empty strip is taken out and the two sides join"><br><b>Cut out.</b> Removes the part you don't need. It can mark the join with a dashed line.</td>
</tr>
<tr>
<td><img src="docs/en/yz.webp" width="100%" alt="The selected area is pasted into an AI chat"><br><b>Ask AI.</b> Opens the service you choose in your browser and pastes the picture. You send the message.</td>
<td valign="top"><b>Hide personal data.</b> <code>Ctrl+Shift+B</code> finds and erases e-mails, phone numbers, IP addresses, card numbers, IBANs, ID numbers, keys and passwords. Text recognition can miss things, so look the picture over before you share it.</td>
</tr>
</table>

### Everything

| | |
|---|---|
| **Capture** | An area, a window, the monitor under the cursor, the last area again, or a long page while it scrolls |
| **Mark up** | Arrows, text, boxes, ellipses, lines, freehand, highlighter, numbered steps, spotlight, magnifier |
| **Hide** | Pixelate, blur or erase; hide only the text; let it find personal data |
| **Read** | Text recognition (OCR) and QR codes, straight to the clipboard |
| **Measure** | Distances in pixels, the colour under the cursor, snapping to content |
| **Search** | Visual search with Google Lens or Bing |
| **Present** | Gradient background, padding, shadow and rounded corners |
| **Keep at hand** | Pin a capture on top of other windows, drag it into another app, or find it in the history |
| **HDR** | Corrects colours on monitors with HDR turned on |

## Screenshots

| | |
|---|---|
| ![Selecting an area](docs/en/secim.png) | ![Editor](docs/en/duzenleyici.png) |
| **Selection.** Size next to the cursor, a loupe for exact edges. | **Editor.** Everything you draw stays editable. |
| ![Background](docs/en/arkaplan.png) | ![Shortcuts](docs/kisayollar.png) |
| **Background.** Ready to share. | **Shortcuts.** All can be changed; each command can have two. |

The people and figures in the images are samples.

## Shortcuts

| Keys | Action |
|---|---|
| `Ctrl+Shift+1` | The monitor under the cursor |
| `Ctrl+Shift+2` | Select an area |
| `Ctrl+Shift+3` | Read text or a QR code |
| `Ctrl+Shift+4` | Visual search |
| `Ctrl+Shift+5` | Scrolling capture |
| `Win+Shift+Y` | Ask AI |
| `Ctrl+Shift+6` | Measure pixels on screen: how far the colour under the cursor runs in all four directions; `Shift`+wheel changes the colour tolerance, a click copies the size. The ruler in the editor (`U`) works the same way |

To add a second shortcut to a command, press **+** on its row in Settings. F1–F24, Insert, Home, End, Page Up/Down, Pause, Print Screen, Scroll Lock and media keys also work alone, so a spare key you remapped to F15, for example, can be a shortcut.

<details><summary>While selecting and in the editor</summary>

**Selecting:** drag an area · click a window · `L` loupe · hold `Z` for 8× zoom · hold `Ctrl` for a slow cursor · arrows or `WASD` move 1 px · `Shift` square · `Space` moves the selection · `Enter` whole monitor · `Esc` cancel

**Tools:** `V` select · `A` arrow · `T` text · `U` ruler · `R` rectangle · `G` background · `F` freehand · `M` magnifier · `B` blur · `H` highlighter · `S` spotlight · `C` counter · `O` ellipse · `L` line · `K` cut out

**Output:** `Ctrl+Shift+C` copy · `Ctrl+S` save · `Ctrl+Shift+S` save as · `Ctrl+P` pin · `Ctrl+O` read text · `Ctrl+F` visual search · `Ctrl+J` ask AI · `Ctrl+Shift+B` find personal data · `Ctrl+H` history

**Colour:** `Tab` copies the colour under the cursor

</details>

## Light on the computer

Only a small watcher for the shortcuts and the tray icon stays in memory. Capture and editing run in a separate process that closes with its window, so the memory goes back to Windows.

| Measured with version 1.2 on one computer with two monitors | |
|---|---|
| Idle, private memory in use | about 0.1 MB |
| Shortcut to selection screen | about 115 ms |
| Selection to editor | about 40 ms |

## Privacy

- Text recognition runs on your computer, with the engine built into Windows.
- Visual search uploads the area you select to Google or Bing, and only when you use it. Ask AI uploads the picture to the service you choose.
- Once a day Vizor asks GitHub for the latest version. GitHub sees your IP address when it does; no pictures or usage data are sent. You can turn this off in Settings > Genel (General). Vizor sends nothing else.
- The last 12 captures are kept in a local folder so you can go back to them. They are deleted when Vizor quits and when it starts.
- Permanent history is off by default. If you turn it on, captures stay on your computer only, for the time you choose, as they were before anything was hidden.

## Install

Download `Vizor.exe` from [Releases](https://github.com/mertflx/Vizor/releases/latest), put it in a folder of your choice and run it. It lives next to the clock. It was developed and tested on 64-bit Windows 11.

Vizor tells you when a new version is out. If you choose **Güncelle** (Update), it downloads the file, compares its checksum with the one on GitHub and renews itself once the open Vizor windows are closed. To check by hand: Settings > Hakkında (About). Version 1.5.1 and earlier don't have this; quit Vizor and replace the file yourself.

The file isn't signed, so Windows may show a warning the first time.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools with a Windows SDK.

```powershell
cargo build --release
```

`Vizor.exe --selftest <folder>` tests the core. `Vizor.exe --uitest <folder>` tests the windows on your real monitors. Both write a report into the folder and draw their own sample images.

The animation at the top is a drawn scene ([`yakin-plan.html`](docs/kaynak/yakin-plan.html)). The other images on this page are made from the app's own windows by `Vizor.exe --tanit <folder>` and the scenes in [`docs/kaynak`](docs/kaynak).

## Licence

[MIT](LICENSE). The packages it uses are listed in [THIRD-PARTY.md](THIRD-PARTY.md).

Inspired by [Shottr](https://shottr.cc) on macOS. Vizor is a separate project and isn't affiliated with it.
