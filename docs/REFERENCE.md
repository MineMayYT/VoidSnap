# VoidSnap for Windows x64

VoidSnap is an offline Win32 capture utility. This build is a release candidate. See BENCHMARKS.md for measured results, tested configurations and limits.

## Start

Extract the complete folder and open **VoidSnap.exe**. Keep the two EXEs together. The full package also needs its local **ffmpeg.exe** for video and AVIF. The first launch opens a frozen desktop. Press Esc to return to the tray. Left-click the tray icon for a new selection, right-click for Settings and Exit. Exit the old resident before replacing a version. No installation or administrator access is required. The executables are unsigned.

Default output is **%USERPROFILE%\Pictures\VoidSnap**. The portable INI beside the executable can be moved by turning Portable mode off. The normal location is **%LOCALAPPDATA%\VoidSnap\VoidSnap.ini**. A writable folder is needed for portable settings. Startup is opt-in. If Print Screen is busy, check the tray tooltip and change the conflicting shortcut under Settings → Hotkeys. Windows can reserve Print Screen for its own capture tool.

| Shortcut | Action |
| --- | --- |
| Win + Shift + S or Print Screen | Open the capture panel with screenshot and video modes |
| Ctrl + Print Screen | Capture the virtual desktop |
| Alt + Print Screen | Capture the visible bounds of the foreground window |
| Ctrl + Shift + R | Start or stop desktop recording |
| Esc | Cancel the overlay or stop the focused recording panel |
| R / Q / C / E / H | Rectangle, square, circle, ellipse, heart |
| L / G / W / F | Freehand, polygon, window, full desktop |
| S / V | Screenshot or video mode |
| M / P / A / T | Move, pen, arrow, text in the editor |
| Ctrl + Z / Ctrl + Y | Undo or redo |
| Ctrl + C / Ctrl + S / Ctrl + Shift + S | Copy, save, save as |
| Delete / Enter | Delete the selected object or confirm |

For a different start action, run `VoidSnap.exe tray`, `VoidSnap.exe settings`, `VoidSnap.exe full`, `VoidSnap.exe active` or `VoidSnap.exe record`. The tray process owns the four global bindings. The cancel shortcut is local to the overlay. Esc also remains a local escape key.

## Selection and editing

1. Drag to select. Shift locks the aspect ratio and Alt draws from the center. Click to pick a visible window. For a polygon, click the vertices and right-click or press Enter to close. Use the wheel for the pixel magnifier.
2. With the pointer, drag inside the selection to move or drag an edge or corner to resize. Use arrows to move by one pixel, Shift + arrows by ten. The dashed rectangle beside the editor opens selection tools. Use plus or minus selection, choose a shape and draw it. The check mark returns to editing.
3. Pick an editing icon or open the three-dot menu. Hover for the tool name. The secondary strip changes width, opacity and ink. Use the eyedropper to sample the original desktop. Click the palette or ink dot for the color wheel. Drag toward the edge for higher saturation. Adjust brightness with the slider or mouse wheel. Enter accepts and Esc cancels the preview. To set a default, click the color chip next to Ink RGB or Background RGB in Settings, or edit the six hex digits directly. Click Apply to save. Text starts with a click. Type, then press Enter to finish typing.
4. Pointer selects annotations by their bounding boxes, most recent first. Select, drag, resize or adjust the style. Eraser removes whole objects. Rotate and resize cycle the export transform. Rotation appears on confirmation. Crop limits the output rectangle. Redact replaces the marked area with opaque black in the flattened pixels. Use solid redaction for secrets. Blur and pixelation are visual effects.
5. Enter uses automatic copy and save preferences. If both are off, Enter copies. Explicit copy and save are independent. Save As follows the extension you type. Escape discards the session. Exported images contain no editable layers or source metadata.

The timer on the screenshot toolbar sets the delay for the **next** capture. In video mode it changes the current countdown. Opening settings from the selection toolbar ends the current selection. Changes apply to the next session. Click a value to change it, right-click to cycle in reverse. For numeric or text values type and press Enter. Paths accept Ctrl + V. Click Apply. Available filename tokens are `{date}`, `{time}` and `{ms}`.

## Recording

Select Video before drawing, or press V with a selection. Use the record button or Enter. The resident shortcut starts a full-desktop capture directly. The floating panel shows recording time, approximate output size, pause and stop. Drag its label to move it. Space pauses or resumes while focused. Keep the panel visible. Output finalization can continue after Stop.

System audio and microphone are **off by default**. Set independent nonzero volumes under Recording to use the Windows default endpoints. Audio is mixed into one stereo track. Video uses a bounded synchronous pipe. If the encoder stalls for too long the session stops with an error. For lower latency try fewer frames per second, a smaller region or a smaller video scale. A 120 FPS setting requests a cadence and does not guarantee unique frames.

MP4 and MKV accept H.264, HEVC and AV1. WebM requires AV1. Bitrate mode probes Media Foundation hardware, NVENC, Quick Sync and AMF, preferring the selected backend, then uses a software codec if the probes fail. Quality mode uses software CRF. Two pass performs a second encoding stage on disk. Static frame skipping is optional. Odd video dimensions are padded to the next even number at 100% scale. Masks are composited onto Background RGB. Lossless video requires even dimensions, 100% scale and H.264 RGB. Audio is still compressed.

**Recovery.** During capture, the output folder holds an incremental `.recording.mkv` and, with audio, a raw `.recording.pcm`. They may contain sensitive material. Successful finalization removes them. After interruption keep a copy of the originals. The following commands from the full bundle can remux readable clusters. Substitute actual file paths. A truncated first cluster may be unrecoverable.

```powershell
.\ffmpeg.exe -i "clip.recording.mkv" -c copy "recovered.mkv"
.\ffmpeg.exe -i "clip.recording.mkv" -f s16le -ar 48000 -ac 2 -i "clip.recording.pcm" -c:v copy -c:a aac "with-audio.mkv"
```

## Compression

PNG always uses lossless compression and adaptive filters with a palette for suitable images. WebP supports lossless or lossy encoding. JPEG uses the selected background for transparent areas. For exact pixels choose PNG or lossless WebP and 100% scale. Lossless rejects JPEG and AVIF. High Quality, Balanced, Small and Extreme use quality ranges of 88–96, 68–86, 45–67 and 20–44. Custom fixes the requested quality. Adaptive quality samples adjacent pixel equality as a simple flat-content heuristic.

Set Target KiB to zero to disable the limit. 512, 1024, 5120, 10240 and 25600 correspond to 0.5, 1, 5, 10 and 25 MiB. Image targeting tries the highest acceptable quality within the preset, then searches within that range. The confirmation view uses the encoded size, the ratio to raw RGBA bytes and decoded colors. Click Back to revise the capture. A target that cannot be met produces an error without changing the selected resolution. Video targeting uses actual duration and audio rate after recording, asks before reducing bitrate and checks the resulting size. It cannot guarantee the target in advance.

## Build

Use Windows x64, Visual Studio Build Tools with Desktop development with C++ and Windows SDK, and rustup. The checked-in toolchain file pins stable Rust 1.101.0. Cargo downloads crates only for building. Runtime does not need a connection.

```powershell
.\build.ps1 -Test -FFmpeg "C:\path\to\ffmpeg.exe"
# With cached dependencies, add -Offline.
cargo build --release --locked
cargo test --release --locked --bin VoidSnapEngine
```

The build script creates a package directory and a matching ZIP in dist. Use the full bundle's FFmpeg for the same codec support. No FFmpeg import library, browser or video service is required. Use a clean dist directory for a build without codecs. For the opt-in display integration test put ffmpeg.exe in the directory containing the Cargo test binary printed by `cargo test --release --no-run --bin VoidSnapEngine`. Then run `cargo test --release --bin VoidSnapEngine -- --ignored integration --nocapture`. This captures a real 320 × 180 desktop region and default audio output. Review or delete the resulting checks folder after testing. The separate ignored test clipboard_empty_only verifies DIBV5 and PNG clipboard transfers when the Windows clipboard is empty. It refuses to overwrite existing clipboard contents. Run it in a separate process with `cargo test --release --bin VoidSnapEngine -- --ignored clipboard_empty_only`.

Run benchmark.ps1 beside the executable with other instances closed. It opens and closes one real selection, records resident CPU and enumerates memory for the process tree. GPU counters without a matching instance are reported as null. It uses no working-set trimming.

## Implementation and limits

- Rust Win32 message loops and a separate, disposable engine. Direct2D displays the frozen bitmap and toolbars. DirectWrite renders interface text. The supplied SVG set is rasterized at build time into high-resolution icon masks. Tiny-skia renders selection and annotation paths. Undo stores vector states with shared point arrays, capped at 100 checkpoints.
- DXGI Desktop Duplication uses D3D11 staging readback. GDI is a compatibility fallback. The path includes CPU copies and is not end-to-end zero-copy. Selection movement and effects can redraw large areas. Extended-range float output uses an approximate linear luminance shoulder and sRGB conversion. This has not been calibrated for HDR monitors.
- Window capture uses visible screen bounds. Overlapping windows are included. Recording tracks movement and ends on resize, minimize or disappearance. Protected surfaces can be black. Exclusion of the recording panel depends on Windows display affinity support. A capture driver can include the hardware cursor independently of the cursor setting.
- Video encoding is provided by the local FFmpeg process, including Media Foundation transforms. Native WASAPI audio is buffered and aligned to the video frame count, without a calibrated device latency correction. Preview and compression ratio are provided for still images. Video provides live estimates and a post-recording size check. There is no interactive decoded video preview.
- Desktop coordinates use physical pixels and a PerMonitorV2 manifest. Toolbar sizes are constrained to the active monitor. Large virtual desktops are limited by the Direct2D render target and available RAM. Text entry uses installed Segoe UI Bold and does not implement full IME composition.
- The full package contains the local codec binary. The smaller package supports PNG, JPEG, WebP and the still editor. Add the same ffmpeg.exe beside the engine for AVIF and recording. See THIRD-PARTY.txt.
