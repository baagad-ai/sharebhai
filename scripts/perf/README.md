# Performance harness

Measures the server, the desktop app and the web pages, and writes every number to one JSON file. Run it before and after a change and compare the two files.

```
node scripts/perf/bench.mjs --label <name> --out <dir> [--only server,app,web] [--repeat N]
```

- `--label` names the run. The result is `<dir>/<label>.json`. A compact table is printed too.
- `--only` picks suites. Default is all three.
- `--repeat` is how many times the noisy metrics run. The reported value is the median and the JSON keeps every run. Default 3. Cold starts of the server always run 5 times. Idle windows run once.
- `--cache <dir>` is where the 1 GiB test file lives. Default: `sharebhai-perf-cache` in the user temp folder. It is made once and reused, with its SHA-256 beside it.
- `--port-base <n>` moves the ports. Default 19800.
- `--server-exe` and `--app-exe` override the binaries.

Needs Node 24 or newer (tested on 26), Windows PowerShell, and the Playwright package already in `web/node_modules`. Nothing is installed. If Playwright's Chromium is missing it falls back to the installed Edge.

## Before you run it

Build the server, the web pages and the perf copy of the app into the shared perf target folder:

```
$env:CARGO_TARGET_DIR = "C:/Users/<you>/.cargo-targets/sharebhai-perf"
npm --prefix web run build
cargo build --release --workspace
```

Then build the perf copy of the app. It has its own identifier, so it never meets your installed sharebhai:

```
$env:TAURI_CONFIG = '{"identifier":"dev.sharebhai.perf"}'
cargo build --release -p sharebhai
Remove-Item Env:TAURI_CONFIG
New-Item -ItemType Directory -Force "$env:CARGO_TARGET_DIR/perf-app"
Copy-Item "$env:CARGO_TARGET_DIR/release/sharebhai.exe" "$env:CARGO_TARGET_DIR/perf-app/sharebhai-perf.exe"
```

The harness refuses to start the app unless that file holds the perf identifier.

## What it never touches

- Everything binds to `127.0.0.1` on ports from 19800. No LAN socket, no Firewall prompt, no clash with a real copy on 8787.
- Every run uses a fresh temp data folder and a temp receive folder. Both are deleted at the end.
- Before any test the harness turns off both clipboard settings (`phoneClipboardToPc`, `pcClipboardPush`) and the Explorer menu and Start with Windows, so the real clipboard, the registry and the Send to folder are left alone. Nothing from the clipboard is read or saved.
- The app runs under its own perf identifier, so its WebView2 folders (island and panel) live under that identifier in LOCALAPPDATA. The harness empties only that identifier's folder before and after the runs. It never sets `WEBVIEW2_USER_DATA_FOLDER`, because that variable would put the panel in the island's browser group. After the app runs, the harness looks for the test verb (`sharebhai-dev`) in the Run key, the Explorer menu key and the Send to folder, and for the perf identifier anywhere in `HKCU\Software`. If it finds the verb it runs the app's own `--unregister-menu`. It never touches the real verb. It will not start the app if the test verb is already there.
- It stops only processes it started, by PID, with their children.
- The mouse and keyboard are never used.

## Suites and metrics

Server (`phone-share.exe`):

- `startup_ms`: spawn to first 200 from `/api/health`, median of 5 cold starts.
- `idle_*`: CPU per minute, private and working-set MB after 30 s with nothing paired.
- `text_latency_*`: 200 texts PC to phone and 200 phone to PC, p50, p95, max.
- `upload_*` and `download_*`: a 1 GiB file, streamed from disk the way the phone does (a `PUT /api/upload` with a body and a ticketed `GET /api/dl/...`). MB/s, peak memory, server CPU per GiB, and a size and SHA-256 check.
- `burst_*`: 200 files of 64 KiB, one at a time and four at a time.
- `history_*`: 2000 text items and 50 files, then the calls the island and the phone make on load (`/pc/api/state`, `/pc/api/items?limit=100`, the phone WebSocket history message), p50 and p95 over 50 calls, and response sizes.
- `idle_after_load_*`: 30 s idle with both WebSockets open on the loaded server.
- `restart_startup_ms_2050_items`: restart on that data folder.

App (`sharebhai-perf.exe`, real Tauri and WebView2):

- `startup_window_ms`: spawn to the island window existing.
- `startup_first_page_connection_ms`: spawn to the first WebView2 connection to the local server.
- `startup_first_shape_post_ms`: spawn to the page's first `POST /pc/api/island/shape`, read from the page's resource timing over a WebView2 debug port that is open only for these runs.
- `settled_*`: process count, private MB, working-set MB of the whole tree 20 s after the window appears.
- `idle_cpu_ms_per_min` and `idle_split_by_process`: 60 s idle, split by browser, renderer, GPU, utility and the Rust process.

Web (headless Chromium against the server):

- Island at 1360 by 860, closed and with the strip open, empty and with 2000 history items. Over 10 s idle: task, script, layout time, layout and style recalc counts, JS heap, DOM nodes, running and infinite animations.
- Phone page at 390 by 844 with a paired session, empty and with 2000 items. Load event, first contentful paint, requests and bytes, then the same idle numbers.
- `web.dist.*`: JavaScript, CSS and font bytes per entry, raw and gzip, found by following the built HTML. The server sends these uncompressed, so raw is what travels.

A metric that cannot be measured is `null` in the JSON, with the reason under `notMeasured`.

## Process sampling

`probe.ps1` starts one PowerShell that compiles `probe.cs` and prints a line every 250 ms. Each line lists the root process and all its descendants (by parent process id, so WebView2 children count): working set, private bytes and CPU time per process. `sampler.mjs` sums them. CPU of a process that exits mid-window still counts. The sampler is outside the measured tree, so its own CPU is not in the numbers. `conhost.exe` is left out because only a harness launch creates it.

## Reading the numbers

- Loopback transfers are fast. Compare runs on the same machine, not against phone Wi-Fi speeds.
- CPU time has a resolution of about 15 ms per process. A 0 for idle server CPU means below that.
- Close other heavy programs while it runs. The run takes about 10 minutes.

## Measuring the native island

Set `SHAREBHAI_NATIVE_ISLAND=1` before `node scripts/perf/bench.mjs --only app` to measure the native island. Run the same perf build once without it for the WebView2 island. `app.startup_first_shape_post_ms` is WebView2-only (the page posts its first shape). The native equivalent is `app.startup_first_native_shape_ms`: the first pill built from the core facts, read from the app's log, in ms after process start.
