<img src="docs/media/banner.png" alt="sharebhai: text, links, clipboard and files between your phone and your Windows PC" width="100%">

<p align="center">
  <b>Copy on your phone, paste on your PC. And the other way round.</b><br>
  No phone app, no account, no cloud. Everything stays on your own Wi-Fi.
</p>

<p align="center">
  <a href="https://github.com/baagad-ai/sharebhai/releases/latest"><img src="https://img.shields.io/github/v/release/baagad-ai/sharebhai?label=download&color=5b8cff" alt="Download the latest release"></a>
  <img src="https://img.shields.io/badge/Windows-11-5b8cff" alt="Runs on Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-5b8cff" alt="MIT licence"></a>
</p>

<p align="center">
  <a href="https://github.com/baagad-ai/sharebhai/releases/latest"><b>Download for Windows 11</b></a> &nbsp;·&nbsp;
  <a href="https://sharebhai.pages.dev">Website</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What's new in 0.2.0</a>
</p>

<img src="docs/hero.png" alt="The sharebhai panel on a PC, listing a text, a photo, a link and files, beside the phone page showing items sent both ways" width="100%">

## Meet Bhai

*Bhai* means brother. He is the face at the top of your screen, and he carries things between your phone and your PC. He stays small until something happens.

<img src="docs/media/island.png" alt="Five states of the island: at rest with one phone connected, a photo arriving from an iPhone, report.pdf at 42 percent, sent to iPhone, and the tray that opens when you drag a file to it" width="100%">

He keeps out of the way too. There is no taskbar button, only a tray icon, and he hides while a game or video fills the screen.

## How it works

<img src="docs/media/steps.png" alt="Three steps. Scan the code on your PC with your phone's camera. Check the number and press Allow on the PC. Then share text, links, photos and files both ways." width="100%">

You do this once. Your phone stays paired after a restart, as long as the PC keeps the same address on your network.

## What you can do

- **Share the clipboard.** Copy text or a link on one device and paste it on the other. Copies that a password manager marks as private are never stored or sent.
- **Send files of any kind.** Drag them onto the island, or right-click in Explorer and choose "Send to", then "sharebhai". Nothing is ever overwritten: a second file with the same name gets a number.
- **Find it again.** Press Ctrl+Shift+Space for your recent items. Search them, pin the ones you need, and open photos, videos, PDFs and text in Quick look.
- **Keep things tidy.** Put items on boards, or keep files on a shelf to send later. Old unpinned items clear themselves after 30 days or beyond 2,000 items.
- **Use more than one phone.** Send to one phone, or to all of them at once.

<img src="docs/media/strip.png" alt="The strip of recent items: a text, a link, a photo and a file on its way, with search, filters and a box for sending text" width="100%">

### On your phone

The phone uses the browser it already has. There is nothing to install.

<img src="docs/media/phones.png" alt="Three phone screens: scan the code on your PC, waiting for Allow with the code 4719, and the connected page with shared items. The last phone has HTTPS turned on." width="100%">

## Install

You need a 64-bit PC with Windows 11.

1. Download the installer from the [latest release](https://github.com/baagad-ai/sharebhai/releases/latest).
2. Run it. It installs for your user and does not ask for administrator rights.
3. Follow the short setup in the island: Welcome, Wi-Fi sharing, Add your phone.

Updating from 0.1.0? Quit sharebhai from its tray icon, then run the new installer. Your history, settings and paired phones stay.

> [!NOTE]
> **Windows will warn you about the installer.** sharebhai is not code-signed yet, so SmartScreen shows "Windows protected your PC". Select "More info", then "Run anyway". Only do this for a file from the [official release page](https://github.com/baagad-ai/sharebhai/releases). To check the file, run `Get-FileHash .\sharebhai_0.2.0_x64-setup.exe` in PowerShell and compare the result with the SHA-256 on the release page.

<details>
<summary><b>Firewall and Public networks</b></summary>

**The Windows Firewall prompt.** When sharebhai starts listening on your network, Windows may ask whether to allow sharebhai on private networks. Say yes for private networks. A phone can only reach the PC if Windows lets the connection in. Without it, the QR code opens nothing.

Before that point, sharebhai listens on this PC only. It opens the network listener when you press Continue on the "Let your phone reach this PC" step.

sharebhai serves the phone page on a Private network profile by default. If your Wi-Fi is set to Public, sharebhai says so and asks before it shares. The best fix is to set your home Wi-Fi to Private in Windows Settings. If you choose to share on a Public network anyway, sharebhai remembers that for that network only, and asks again on any other Public network. Settings, Wi-Fi sharing, has "Stop sharing on Public networks" to take it back. If the PC joins a Public network you have not agreed to, sharing closes within about 10 seconds.

If you pressed Deny, or the phone cannot connect, the step says Windows blocked sharebhai and has an "Open firewall settings" button and manual steps.

</details>

<details>
<summary><b>Uninstall</b></summary>

Use "Add or remove programs". The uninstaller removes the start-up entry, the Explorer menu entry, the Send to shortcut and the installed files. It keeps your data folder and the files you received, unless you tick "Delete the application data". It can only remove the firewall rules when you run it as administrator.

</details>

## Privacy

- No telemetry. No analytics. No accounts.
- sharebhai makes no outbound request from the PC. It does not fetch link titles or previews.
- The phone page loads nothing from outside the PC.
- Nothing is sent to a cloud or a relay. Phones and PC talk directly on your network.
- History is stored in a local SQLite file in `%APPDATA%\sharebhai`. You can delete items, clear unpinned items, or set how long they are kept.
- Received files go to `Downloads\sharebhai`, or a folder you pick. Deleting an item from history does not delete the file.

## Securing a phone

<details>
<summary><b>Turn on HTTPS for a phone (optional)</b></summary>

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

</details>

## Good to know

sharebhai is a beta. It has been tried on few phones so far, and reports are welcome in [Issues](https://github.com/baagad-ai/sharebhai/issues).

- Keep the phone page open during a transfer. A locked screen may pause it, and there are no background notifications on the phone.
- If the PC's address changes, a phone loses its pairing. Scan the code again.
- On Android, the phone's clipboard is read when the page is in focus. Clipboard on iPhone is unverified.
- HTTPS setup is not fully tested on real phones. Some Android versions may reject certificates you install yourself, and some iOS versions may not show the trust switch.
- Files over the size limit are refused. The limit is 4 GB, and you can change it in Settings. If you lower it while a phone is sending, the phone may show a network error instead of a clear message.
- If another program already uses Ctrl+Shift+Space, the island still works with the mouse.
- Not here yet: copying images through the clipboard, extra hotkeys, the Android share sheet, pausing transfers, HEIC previews, Windows notifications and a light theme.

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

The pictures in this file are made from the app's own preview pages with sample data. To make them again, run `node brand/shots.mjs <folder>`, then `node brand/build.mjs readme <folder>`.

## Licence

MIT. See [LICENSE](LICENSE).

Third-party software and assets, with their licences, are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). The installer puts it, and LICENSE, next to `sharebhai.exe`. Regenerate it with `powershell -File scripts\notices.ps1`.
