<p align="center"><strong>English</strong> · <a href="README.ru.md">Русский</a></p>

![VoidSnap for Windows x64 — Win + Shift + S](docs/voidsnap.svg)

<p align="center">
  <strong>Freeze the desktop. Mark what matters. Copy it or record it.</strong><br>
  Windows 10 &amp; 11 · Rust · Native Win32 · Works offline
</p>

<p align="center">
  <a href="#download">Download</a> · <a href="#capture">Capture</a> · <a href="#edit">Editor</a> · <a href="#video">Recording</a> · <a href="#settings">Settings</a> · <a href="#windows">Snipping Tool</a> · <a href="#build">Build</a>
</p>

<a id="download"></a>
## Download

| Windows x64 · 0.9.0 RC2 | What you get |
| --- | --- |
| **[Full portable ZIP](https://github.com/MineMayYT/VoidSnap/releases/download/v0.9.0-rc.2/VoidSnap-Portable-x64.zip)** · ~38 MiB | Screenshots, annotations, AVIF and video with audio. Includes the FFmpeg executable. |
| **[Stills ZIP](https://github.com/MineMayYT/VoidSnap/releases/download/v0.9.0-rc.2/VoidSnap-Stills-x64.zip)** · ~1 MiB | PNG, JPEG, WebP and the same editor. Video and AVIF require the local codec executable. |

[Release notes](https://github.com/MineMayYT/VoidSnap/releases/tag/v0.9.0-rc.2) · [SHA-256 checksums](https://github.com/MineMayYT/VoidSnap/releases/download/v0.9.0-rc.2/SHA256SUMS.txt) · [Performance tests](BENCHMARKS.md)

1. Extract the whole ZIP to a writable folder. Keep the executables together. These builds are unsigned.
2. Open **VoidSnap.exe**. Drag a rectangle on the frozen desktop.
3. Press **Enter** to copy and save, **Ctrl + C** to copy only, or **Esc** to cancel. The default destination is `%USERPROFILE%\Pictures\VoidSnap`.

Left-click the tray icon for the next shot. Right-click it for **Settings** or **Exit VoidSnap**. The first run keeps the tray process active. Starting with Windows is optional.

> [!TIP]
> Want a round avatar? Press <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd>, then <kbd>C</kbd>, drag a circle and press <kbd>Enter</kbd>. The default PNG keeps the corners transparent.

<a id="capture"></a>
## Capture

![Capture toolbar with screenshot mode and a rectangle selected](docs/capture.svg)

| Global shortcut | Action |
| --- | --- |
| <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> or <kbd>Print Screen</kbd> | Open the capture toolbar |
| <kbd>Ctrl</kbd> + <kbd>Print Screen</kbd> | Capture the whole virtual desktop across monitors |
| <kbd>Alt</kbd> + <kbd>Print Screen</kbd> | Capture the visible bounds of the active window |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> | Start or stop desktop recording in the full package |

**Toolbar, left to right.** Camera and video switch modes. The next six buttons pick the selection. The timer changes the **next** screenshot delay or current video countdown. The gear opens settings and ends the selection session. The cross discards it. **•••** opens more tools.

| Shape | Key | Gesture |
| --- | --- | --- |
| Rectangle · Square | `R` · `Q` | Drag between opposite corners. |
| Circle · Ellipse | `C` · `E` | Drag across the desired bounds. |
| Heart | `H` | Drag to size the symmetrical curve. |
| Freehand · Polygon | `L` · `G` | Draw and release, or click vertices and right-click to close. Enter closes a polygon too. |
| Rounded rectangle | **•••** | Set the radius in **Editor** before drawing. |
| Window · Full desktop | `W` · `F` | Click a visible window, or select all monitors at once. |

Use **Shift** to lock proportions and **Alt** to resize from the center. Drag inside the selection to move it. Arrow keys move one pixel, **Shift + arrows** move ten. The wheel changes the magnifier. To combine regions, open the dashed rectangle in the editor, choose **+** or **−**, pick a shape and draw again.

<a id="edit"></a>
## Edit on the frozen desktop

![Main editor toolbar and the expanded tools underneath](docs/editor.svg)

The second row shows the **•••** menu. Hover a button for its label. The white tile marks the selected tool.

| Buttons in order | What they do |
| --- | --- |
| Pointer · Pen · Highlighter | Move or resize an annotation, draw a smooth stroke, or highlight with translucent ink. |
| Line · Arrow · Rectangle · Ellipse | Drag to draw a line, point to a detail or outline a region. |
| Text · Pixelate · Eraser | Click and type, then press Enter. Drag for mosaic blocks. Click an annotation to erase it. |
| Undo · Redo | Step through vector edits with **Ctrl + Z** and **Ctrl + Y**. |
| Copy · Save · Close | **Ctrl + C** copies. **Ctrl + S** saves. **Esc** closes without exporting. |
| Dashed rectangle · More | Return to selection tools or open the second row. |
| Pencil · Rounded rectangle · Circle · Number | Draw a finer stroke, outline a shape or click to place the next numbered marker. |
| Blur · Redact · Eyedropper | Soften a region, cover it in solid black or sample the original desktop color. |
| Crop · Rotate · Resize | Limit the output area, rotate export in 90° steps or cycle the output scale. |
| Delete · Clear · Save As · Settings | Delete one object, remove all annotations, select a destination with **Ctrl + Shift + S**, or open preferences. |

Click the **palette** or the **color dot** on the style strip. Drag around the wheel to change hue, toward the center for less saturation, or up and down the slider for brightness. The mouse wheel also changes brightness. Pick one of ten swatches for a quick change. **Done** or **Enter** accepts the color. **Esc** restores the previous color. The strip also controls line width and opacity.

![VoidSnap color wheel, brightness slider and ten swatches](docs/color-wheel.png)

Choose **Pointer** to select an existing object first. **Delete** removes it. While editing, **M**, **P**, **A** and **T** switch to pointer, pen, arrow and text.

> [!IMPORTANT]
> Use **Redact** for sensitive text. Blur and pixelation can leave details recognizable. Check the exported image before sharing. Window capture includes other windows covering the selected area.

<a id="video"></a>
## Record a region

![Recording controls with elapsed time, estimated size, pause and stop](docs/recording.svg)

1. In **Settings → Recording**, increase **System volume %** for desktop sound or **Mic volume %** for voice. Both start at zero. Enabled sources are mixed into a stereo track.
2. Press **Win + Shift + S**, then **V**. Draw any selection, press **Enter** or click Record, and wait for the countdown.
3. Drag the REC label to move the panel. The counters show elapsed time and approximate size. Click Pause or press **Space** with the panel focused. Use the square Stop button to finish. Wait for finalization before moving the file.

MP4 and MKV support H.264, HEVC and AV1. WebM uses AV1. Window recording follows position changes and stops if the window closes, minimizes or changes size. The recording uses the live region, without screenshot annotations.

<details>
<summary><strong>Smaller files, transparent backgrounds and interrupted recordings</strong></summary>

- **Target KiB** accepts 512 for half a MiB, 1024 for 1 MiB or 5120 for 5 MiB. Zero disables the limit. Image targeting searches within the preset. If it cannot fit, choose another preset or a smaller scale. Video targeting uses the final duration and may ask to re-encode.
- PNG is lossless. Choose lossless WebP for another exact option at 100% scale. JPEG and video flatten transparency onto **Background RGB**. Lossless video requires H.264 RGB, even dimensions and 100% scale.
- If recording was interrupted, preserve the `.recording.mkv` and optional `.recording.pcm`. They may contain private content. See the [recovery commands](docs/REFERENCE.md#recording).

</details>

<a id="settings"></a>
## Settings

Right-click the tray icon → **Settings**. Click values to cycle forward, right-click to go back. Type numbers or paths and press **Enter**. Choose **Apply**. Expand any tab below to see the defaults and controls.

<details>
<summary><strong>01　General</strong>　·　Startup and tray</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Start with Windows** | `Off` | Launch the resident at sign-in. Requires tray mode. |
| **Stay in tray** | `On` | Keep shortcuts active after closing the overlay. |
| **Portable mode** | `On`¹ | Store VoidSnap.ini by the EXE. Off uses %LOCALAPPDATA%\VoidSnap. |
| **Capture sound** | `Off` | Request a system sound after a successful shot. |

</details>

<details>
<summary><strong>02　Capture</strong>　·　Screenshot defaults</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Copy automatically** | `On` | Copy on confirmation and quick captures. |
| **Save automatically** | `On` | Write a file on confirmation. When both switches are off, Enter still copies. |
| **Include cursor** | `Off` | Draw the pointer on screenshots and video. |
| **Delay (s)** | `0` | Wait 0–60 seconds before freezing the screen. |
| **Magnifier** | `On` | Show a pixel loupe while selecting. |
| **Image format** | `PNG` | Choose PNG, JPEG, WebP or AVIF. |

</details>

<details>
<summary><strong>03　Recording</strong>　·　Video, microphone and desktop sound</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Container** | `MP4` | File type. Also supports MKV and WebM. |
| **Codec** | `H.264` | Choose H.264, HEVC or AV1. WebM needs AV1. |
| **Frames / second** | `30` | Request 1–240 fps. Actual throughput depends on hardware. |
| **Countdown (s)** | `3` | Wait 0–30 seconds before recording. |
| **System volume %** | `0` | Desktop playback gain, 0–200%. Zero disables the source. |
| **Mic volume %** | `0` | Default microphone gain, 0–200%. Zero disables the mic. |
| **Show clicks** | `Off` | Outline the cursor while a mouse button is down. |
| **Video kbps** | `8000` | Video bitrate in Bitrate mode, 100–300000 kbps. |
| **Audio kbps** | `128` | Select 96, 128, 160 or 192 kbps. |
| **Video scale %** | `100` | Scale output dimensions to 10–100%. |
| **Rate control** | `Bitrate` | Bitrate sets a rate. Quality uses software CRF. Two pass re-encodes after recording. |
| **Static frames** | `Keep` | Skip drops repeated frames for a variable frame rate. |

</details>

<details>
<summary><strong>04　Compression</strong>　·　Quality and size</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Preset** | `Balanced` | Lossless, High Quality, Balanced, Small, Extreme or Custom. |
| **Custom quality** | `85` | Quality value from 1 to 100 for Custom. |
| **Target KiB** | `0` | Set a size goal. Zero disables it. |
| **Image scale %** | `100` | Output dimensions from 5 to 100% of the original. |
| **Background RGB** | `000000` | Pick a swatch or type six hex digits for the background in opaque exports. |
| **Preview on save** | `Off` | Inspect output size, compression ratio and colors before saving a screenshot. |
| **Adaptive quality** | `On` | Use a simple flat-color check to adjust lossy quality within the preset. |

</details>

<details>
<summary><strong>05　Editor</strong>　·　Drawing and selection geometry</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Stroke (px)** | `4` | Base width of strokes, 1–80 pixels. |
| **Opacity %** | `100` | Ink opacity from 5 to 100%. |
| **Ink RGB** | `FFFFFF` | Click the swatch for the color wheel or type six hex digits. Apply saves the default for new captures. |
| **Corner radius** | `22` | Rounding in pixels, 0–1000. |
| **Lasso smoothing** | `2` | 0–5 smoothing passes on freehand paths. |

</details>

<details>
<summary><strong>06　Appearance</strong>　·　Overlay and animation</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Animations** | `On` | Animate the toolbar and selection handles. |
| **Dimming %** | `52` | Darken the area outside the selection by 10–90%. |
| **Border (px)** | `2` | Selection outline width, 1–6 pixels. |

</details>

<details>
<summary><strong>07　Hotkeys</strong>　·　Shortcut assignments</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Selection** | `PrintScreen` | Open the toolbar. Win + Shift + S remains an additional shortcut. |
| **Entire desktop** | `Ctrl+PrintScreen` | Capture all monitors. |
| **Active window** | `Alt+PrintScreen` | Capture the foreground window bounds. |
| **Start / stop** | `Ctrl+Shift+R` | Toggle recording. |
| **Cancel** | `Esc` | Cancel locally. Esc remains an escape key. |

</details>

<details>
<summary><strong>08　Storage</strong>　·　Folder and filenames</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Save directory** | `Pictures\VoidSnap` | Paste an absolute folder path with Ctrl + V. |
| **Filename** | `VoidSnap_{date}_{time}_{ms}` | Use the date, time and millisecond tokens in any order. |

</details>

<details>
<summary><strong>09　Performance</strong>　·　Capture and encoding backends</summary>

| Setting | Default | What it changes |
| --- | --- | --- |
| **Hardware encoding** | `On` | Try hardware encoders in Bitrate mode before software fallback. |
| **Preferred encoder** | `Auto` | Try Media Foundation, NVENC, AMF or Quick Sync first if available. |
| **Desktop duplication** | `On` | Use DXGI with a GDI fallback. Turn off to try GDI directly. |

</details>

¹ Both portable archives include a local INI. Without it, the app uses the current Windows profile. The first four shortcut rows are global. To rebind one, click its value and press the new combination. The tray tooltip reports busy shortcuts. When Windows reserves **Win + Shift + S**, the resident uses a local keyboard hook for that combination. It does not record typed text.

<a id="windows"></a>
## Optional Windows integration

**You can keep Snipping Tool installed.** If the two apps compete for a shortcut, exit VoidSnap from its tray menu to release the binding. Turn off **Start with Windows** to keep it released at sign-in.

The ZIP files include two optional scripts. Run them individually from the extracted folder in Windows PowerShell. Removal asks for confirmation and only targets the current user's Store package. Save unfinished snips first. No script runs when VoidSnap starts.

[Remove Snipping Tool](scripts/Remove-SnippingTool.ps1) · Add `-WhatIf` to preview.

```powershell
.\scripts\Remove-SnippingTool.ps1
```

[Restore Snipping Tool](scripts/Restore-SnippingTool.ps1) · Requires internet for the [Microsoft Store download](https://apps.microsoft.com/detail/9mz95kl8mr0l). If [WinGet](https://learn.microsoft.com/windows/package-manager/winget/install) cannot complete installation, select **Install** on the Store page. This reinstalls the app without recovering prior settings.

```powershell
.\scripts\Restore-SnippingTool.ps1
```

<a id="build"></a>
## Build from source

Install rustup, Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. The project pins Rust 1.101.0 for x64 MSVC. Run in PowerShell.

```powershell
git clone https://github.com/MineMayYT/VoidSnap.git
cd VoidSnap
.\build.ps1 -Test
```

For the full build, pass `-FFmpeg "C:\path\to\ffmpeg.exe"`. Use a clean dist directory. Launch `VoidSnap.exe` inside the new folder under `dist`. Cargo needs the dependencies cached for `-Offline`. Normal app use is offline.

### Performance and limitations

In one local run the tray used **1.59 MiB private memory** and **9.96 MiB working set**. One shortcut message took **315 ms** to bring up the overlay. These are sample measurements. The full application uses more memory while capturing or encoding. HDR mapping is approximate. Test your own microphone, DPI setup and frame rate before a long recording.

[Technical reference](docs/REFERENCE.md) · [Test report](BENCHMARKS.md) · [Third-party notices](THIRD-PARTY.txt) · [Report a problem](https://github.com/MineMayYT/VoidSnap/issues)

The full package runs FFmpeg as a separate program. [FFmpeg 9.0.2 source](https://github.com/FFmpeg/FFmpeg/tree/n9.0.2) · [Windows build provider](https://www.gyan.dev/ffmpeg/builds/) · [FFmpeg GPL terms](docs/FFmpeg-GPL-3.0.txt).
