<img src="docs/media/banner.png" alt="sharebhai: text, links, clipboard and files between your phone and your Windows PC" width="100%">

# sharebhai

sharebhai moves text, links, clipboard items and files between a Windows PC and a phone on the same Wi-Fi. The PC shows a small capsule, the island, at the top of the screen. The phone uses its own browser. There is no phone app, no account, no cloud and no telemetry. Nothing leaves your local network.

Status: 0.1.0, beta, not released yet. The installer is not code-signed. It has not been tested on many phones.

<img src="docs/hero.png" alt="The sharebhai panel on the PC showing a photo, two texts and a link from a phone named Pixel 8, beside the phone page listing the same four items" width="100%">

## How it works

1. Run sharebhai on the PC. The island opens at the top of the screen and shows a QR code. A code lasts 2 minutes; New code makes a fresh one.
2. Scan the code with the phone's camera. The page opens in the phone's browser. The PC asks you to allow the phone.
3. Press Allow on the PC. Send text, links, clipboard items and files in both directions.

The phone keeps its pairing. After a restart of the PC or the phone, you do not scan again, as long as the PC keeps the same address on the network.

## What it does in 0.1.0

- Sends text, links and files from the phone to the PC and from the PC to the phone.
- Syncs the clipboard both ways, for text and links. Items you copy on the PC reach paired phones. Copies that a password manager marks as private are not stored and not sent.
- Keeps a searchable history on the PC, with filters by kind, pins, boards and a shelf for files you want to keep at hand. Old unpinned items are cleared after 30 days or beyond 2,000 items. Pinned items are kept.
- Opens photos, videos, PDFs and text in Quick look from the island's strip or panel.
- Shows Bhai, the island's face, which reacts to what is happening. You can hide it or calm it down in Settings.
- Never overwrites a file. A second file with the same name is saved with a number added.
- Lets you drag files onto the island, or right-click files in Explorer and choose "Send to" then "sharebhai" (or "Share with sharebhai" under "Show more options").
- Remembers paired phones across restarts.
- Ctrl+Shift+Space opens and closes the island's strip. If another program already uses those keys, the island still works from the mouse.
- Optional: "Secure this phone" for HTTPS, described below.
- Installs for the current user, with a "Start sharebhai with Windows" option.

## Install

sharebhai runs on Windows 11 on a 64-bit PC. Other systems are not supported.

1. Download `sharebhai_0.1.0_x64-setup.exe` from the release page. [TODO: add the release page link once the repo is public.]
2. Run it. It installs for your user. It does not ask for administrator rights.
3. Leave "Start sharebhai with Windows" ticked if you want sharebhai to open when you sign in. Untick it if not. You can change it later in Settings.

### The installer is not signed

This beta is not code-signed. A SignPath signing application is pending. Until it is approved, Windows SmartScreen shows "Windows protected your PC".

To get past it: select "More info", then "Run anyway". Only do this if you downloaded the file from the official release page. The release page lists the file's SHA-256 checksum. Compare it with the file you have: in PowerShell, run `Get-FileHash .\sharebhai_0.1.0_x64-setup.exe`.

### Uninstall

Use "Add or remove programs". The uninstaller removes the start-up entry, the Explorer menu entry, the Send to shortcut and the installed files. It keeps your data folder and the files you received, unless you tick "Delete the application data".

## First run

The first run is a short setup inside the island: Welcome, Wi-Fi sharing, Add your phone. You can skip it with Esc. A short tour is offered at the end, and you can skip it too.

**The Windows Firewall prompt.** When sharebhai starts listening on your network, Windows may ask whether to allow sharebhai on private networks. Say yes for private networks. A phone can only reach the PC if Windows lets the connection in. Without it, the QR code opens nothing.

Before that point, sharebhai listens on this PC only. It opens the network listener when you press Continue on the "Let your phone reach this PC" step.

sharebhai serves the phone page on a Private network profile by default. If your Wi-Fi is set to Public, sharebhai says so and asks before it shares. The best fix is to set your home Wi-Fi to Private in Windows Settings. If you choose to share on a Public network anyway, sharebhai remembers that for that network only, and asks again on any other Public network. Settings, Wi-Fi sharing, has "Stop sharing on Public networks" to take it back. If the PC joins a Public network you have not agreed to, sharing closes within about 10 seconds.

If you pressed Deny, or the phone cannot connect, the step says Windows blocked sharebhai and has an "Open firewall settings" button and manual steps.

## Securing a phone

By default the phone page loads over plain HTTP on your Wi-Fi. That is fine on a home network you trust. Someone else on the same network could read or change what passes between the phone and the PC.

"Secure this phone" switches that phone to HTTPS. The PC makes its own private certificate authority. You install that certificate once on the phone. After that, the phone opens the page over HTTPS.

Why you might:

- You share a Wi-Fi network with people you do not know.
- You want the browser to treat the page as secure, so more of its features work.

How it works:

- The certificate authority is limited to local-network addresses (private IPv4 ranges, `localhost` and `.local`). It cannot vouch for a public website.
- Server certificates last 30 days. The authority lasts 10 years.
- The authority's private key stays on the PC, encrypted with Windows DPAPI. Only your Windows user on this PC can read it.
- Check the short fingerprint shown on the PC against the one the phone shows before you trust it.

On the phone, the Secure step walks you through it. On Android you install the certificate in Settings, under Security. On iPhone you install the profile, then turn on full trust in Certificate Trust Settings. These steps are unverified on real phones. See the limits below.

If you want to reset it, use "Make a new certificate" on the Security page. Phones then have to secure again.

## Privacy

- No telemetry. No analytics. No accounts.
- sharebhai makes no outbound request from the PC. It does not fetch link titles or previews.
- The phone page loads nothing from outside the PC.
- Nothing is sent to a cloud or a relay. Phones and PC talk directly on your network.
- History is stored in a local SQLite file in `%APPDATA%\sharebhai`. You can delete items, clear unpinned items, or set how long they are kept.
- Received files go to `Downloads\sharebhai`, or a folder you pick. Deleting an item from history does not delete the file.

## Limits and known issues

- Beta. Real-phone testing is still in progress. It has been tried on few phones, and iPhone and Android versions are not listed yet.
- The installer is not code-signed. SmartScreen warns.
- Windows only. There is no phone app.
- The phone page must stay open for transfers and live updates. A locked screen may pause them.
- No background notifications on the phone.
- Clipboard on iPhone is unverified. On Android, the phone's clipboard is read when the page is in focus.
- HTTPS setup on real phones is not fully tested. Some Android versions may reject certificates you install yourself. Some iOS versions may not show the trust switch.
- A phone whose PC address or HTTPS port changes loses its saved pairing. Browsers keep it per address. Scan the code again.
- If you lower the upload size limit while a phone is sending, the phone may show a network error instead of a clear message.
- Files over the size limit are refused. The default limit is 4 GB and you can change it in Settings.
- Uninstall can only remove the firewall rules when you run the uninstaller as administrator.
- Not in 0.1: image clipboard items, extra hotkeys, the Android share sheet, a transfers queue with pause, HEIC previews and Windows notifications. They are planned for later releases.

## Build from source

You need Rust stable, Node.js with npm (built and tested with Node 26), and PowerShell on Windows.

From the repo root:

```powershell
npm --prefix web ci
npm --prefix web run build
cargo build --release
```

Run the island app in development with `cargo run -p sharebhai`. `cargo run` on its own starts the server without the island.

Tests:

```powershell
cargo test --workspace
npm --prefix web run test
```

The gate runs every check. Use `-Fast` while working. It runs typecheck, web tests, the contrast check, the web build, `cargo fmt --check` and `cargo clippy`. Without `-Fast` it also runs the layout check, `cargo test --workspace` and `cargo build --release --workspace`.

```powershell
powershell -File scripts\gate.ps1 -Fast
powershell -File scripts\gate.ps1
```

Tests bind to loopback only, so they never open a Windows Firewall prompt.

To build the installer, run the web build, then this from `app/`:

```powershell
npx --yes @tauri-apps/cli@2.13.0 build
```

The installer lands in `target\release\bundle\nsis`.

### Release builds and signing

`.github/workflows/release-build.yml` builds the installer on GitHub for every `v*` tag, or when run by hand. It uploads the unsigned installer as a build artifact. It does not create a release.

Signing is wired up but off. The `sign` job sends the installer to SignPath and uploads the signed copy. It runs only when the repository variable `SIGNPATH_ENABLED` is `true`. It also needs the variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_POLICY_SLUG`, and the secret `SIGNPATH_API_TOKEN`.

## Licence

MIT. See [LICENSE](LICENSE).

Third-party software and assets, with their licences, are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). The installer puts it, and LICENSE, next to `sharebhai.exe`. Regenerate it with `powershell -File scripts\notices.ps1`.
