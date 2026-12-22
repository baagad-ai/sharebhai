# Changelog

All notable changes to sharebhai are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-22

A smaller, calmer and faster sharebhai.

### New

- **Bhai takes up less room.** At rest, the island is only as wide as his face, plus a small phone icon when a phone is connected. With two or more phones it shows how many. The line of rotating text beside him is gone, and so is its setting.
- **Tray only, everywhere.** Some docks and custom desktops still showed a sharebhai button, and clicking it hid the island. That button is gone.
- **Sending many files from a phone is quicker.** Up to three go at once instead of one after another. Large files still take turns, so small ones don't wait behind them.

### Faster

Measured on one PC, against the code 0.1.0 was built from. Your numbers will differ, and your Wi-Fi is usually the limit.

- The phone page is a 55 KB download, down from 405 KB.
- Sending a file to a phone takes about 80% less processor time on the PC. Receiving one takes about 65% less.
- The part of sharebhai that talks to your phone starts in 82 ms, down from 221 ms.
- Long histories stay light: only the cards near the screen are drawn.

### Fixed

- If you use a custom desktop or shell, clicking the desktop no longer hides the island. It hides only when Windows reports an app that really fills the screen, such as a game or a full-screen video.
- A short Wi-Fi drop no longer wipes the message you were typing on the phone. The page stays where it was and says it is reconnecting.
- When several phones are paired, each one now gets its full recent history.

## [0.1.0] - 2026-12-17

First beta. The installer is not code-signed.

### Added

- The island: a capsule at the top of the screen that opens into a peek, a strip of recent items and a full panel. It is dark only, in a minimal liquid-glass style.
- Bhai, the island's face. Its expression follows what sharebhai is doing: at rest, listening for a phone, busy moving files, happy when something arrives, worried when something needs you, sleepy when no phone is near. Settings can hide it, set its energy (Lively, Calm, Still) and choose what the line beside it rotates through.
- Pairing by QR code. The code lasts 2 minutes and New code makes a fresh one. The PC asks you to allow each phone. Paired phones survive a restart.
- Text, links and files from phone to PC and from PC to phone. Received files never overwrite an existing file. A failed send can be retried.
- Two-way clipboard sync for text and links. Copies marked private by Windows apps are not stored or sent.
- Saved history in a local SQLite file, with search, kind filters, pins, boards, a shelf and retention settings.
- The strip: Recent and Pinned, kind chips, search with /, and Quick look for photos, videos, PDFs and text.
- The panel: Everything, Pinned, Received, Sent, Moving now, boards, Phones, Add a phone, Security and Settings. Several cards can be selected with Ctrl or Shift click and pinned, added to a board or deleted together.
- Drag files onto the island, "Share with sharebhai" in the Explorer right-click menu (each phone, All phones from two phones up, Keep on the island shelf) and "Send to > sharebhai".
- Ctrl+Shift+Space opens and closes the strip.
- First run inside the island: Welcome, Wi-Fi sharing, Add your phone. A separate short tour can be skipped.
- Sharing opens only on Private networks. On a Public network sharebhai asks first, remembers the answer for that network only, and Settings can take it back.
- "Secure this phone": HTTPS from a private certificate authority limited to local-network addresses. The authority's key is encrypted with Windows DPAPI.
- A window that says why sharebhai could not start, for example when its ports are in use, and what to do.
- A per-user installer with a "Start sharebhai with Windows" option, ticked by default, and a Send to shortcut.
- A dark phone page with layouts for phones and tablets.

### Known issues

- Real-phone testing is still in progress.
- The installer is not code-signed. SmartScreen warns.
- A phone loses its saved pairing if the PC's address or HTTPS port changes.
- HTTPS trust on real Android and iPhone is untested.

### Not in 0.1

- Image clipboard items, extra hotkeys, the Android share sheet, a light theme.

[0.2.0]: https://github.com/baagad-ai/sharebhai/releases/tag/v0.2.0
[0.1.0]: https://github.com/baagad-ai/sharebhai/releases/tag/v0.1.0
