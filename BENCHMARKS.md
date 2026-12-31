# VoidSnap 0.9.0 · Windows validation

Local Windows x64 release run on 2026-12-31. NVIDIA GeForce RTX 3050. Virtual desktop 3200 × 1080 with a 1920 × 1080 primary output. Rust 1.101.0 MSVC, LTO, release optimizations and stripped symbols. These are individual samples, not guaranteed maximums or population statistics.

## Memory

All figures below are **bytes**. Private is Process.PrivateMemorySize64. Working is Process.WorkingSet64. GPU figures come from the dedicated and shared usage fields of Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory, summed over matching PID instances. A dash means no GPU instance was returned for that process. No zero was inferred. The application does not trim its working set.

| Session | Process | Private | Working | GPU dedicated | GPU shared |
| --- | --- | ---: | ---: | ---: | ---: |
| Settled idle | VoidSnap | 1,671,168 | 10,444,800 | — | — |
| Selection | VoidSnap | 1,691,648 | 10,661,888 | — | — |
| Selection | VoidSnapEngine | 136,101,888 | 79,597,568 | 51,769,344 | 8,445,952 |
| After dismissal | VoidSnap | 1,691,648 | 10,661,888 | — | — |
| Recording | VoidSnap | 1,691,648 | 10,665,984 | — | — |
| Recording | VoidSnapEngine | 126,525,440 | 91,697,152 | 38,445,056 | 17,547,264 |
| Recording | ffmpeg | 144,912,384 | 96,591,872 | 20,471,808 | 8,667,136 |
| Recording | conhost | 1,257,472 | 7,376,896 | — | — |
| After recording | VoidSnap | 1,691,648 | 10,665,984 | — | — |

The resident had no children at idle. Private idle memory was **1.59 MiB** and working set **9.96 MiB**. The requested sub-1 MiB target was missed. The tray accumulated 0.0 ms of measurable processor time in a 5.006 second sample. Timer resolution and the short observation window preclude a claim of literally zero CPU use. No private memory target was imposed on an active recording. The encoder and engine account for most of it.

## Timings and artifacts

- The stock benchmark script posts WM_HOTKEY to the resident and polls for the selection window to become visible. One run took **315.4 ms** after overlapping display capture and graphics initialization. Before overlap one sample took 452.6 ms. These timings include process launch and scheduling. They exclude physical keyboard latency and do not measure display scan-out. The 30 ms goal was missed.
- Five consecutive full virtual desktop DXGI device creations, grabs and readbacks took 239.2, 194.6, 188.8, 195.1 and 190.3 ms. These figures measure independent sessions, not sustained video throughput.
- Win32 messages drove a selection spanning x = 1800 to 2050, then an annotation and export. The resulting 250 × 220 PNG had a clear corner (RGBA 0,0,0,0) and an opaque interior. The preferences and both main toolbar states were inspected. Settings and editor processes exited with status 0.
- A 320 × 180 synthetic stripe image produced a 458 byte palette PNG, 44,257 byte JPEG and 23,696 byte WebP. The content is deliberately artificial. Real desktop compression will differ.
- The transparent heart test produced PNG 2,854 bytes, WebP 18,354 bytes and AVIF 10,185 bytes. An AVIF alpha regression was corrected by tagging the gray stream separately. The test decoder accepted the resulting file.
- Short 320 × 180, 30 fps shaped recordings were written, then decoded with FFmpeg. MP4 used h264_mf with stereo WASAPI loopback → AAC, MKV used hevc_mf, WebM used libaom-av1. Observed file sizes in that pass were 155,499, 46,761 and 44,920 bytes respectively. Earlier decoded samples had 1.20 s duration. Audio stream presence and duration do not establish perceptual lip sync. Direct NVENC probing failed with the installed driver and bundled encoder. The MF hardware probe succeeded with NV12.
- In the separate process-tree recording test the start command opened a visible control panel, pause/resume messages were sent 350 ms apart, and a second start/stop command finalized the file. The 50% scale H.264 MP4 was 1600 × 540, 2.67 s, 2,507,542 bytes. It decoded successfully. Both the engine and encoder exited. Uncompressed audio and intermediate video are disk-backed.
- Tests cover all ten shape choices, alpha and subtraction, vector annotations, effects and opaque redaction, undo and redo, dimensions after transforms, negative coordinates, targets and lossless constraints. The opt-in integration test exercises actual desktop capture, codecs and default loopback. The clipboard test refused to overwrite existing clipboard contents. Windows denied creation of a separate private clipboard station for an isolation trial. The actual clipboard round trip remains unverified.

## Limits of this validation

No physical key timing, long-session soak, 60–144 Hz animation trace, synthetic A/V offset measurement, independent microphone validation, Windows 10 machine, actual 4K/8K, mixed-DPI transitions, calibrated HDR test, occluded window isolation, offline driver matrix, interrupted-file recovery trial or full two-pass matrix was available in this run. The data does not establish production readiness. Use the included benchmark and the tests described in README.md to repeat the supported checks.
