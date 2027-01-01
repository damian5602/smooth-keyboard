# Smooth Keyboard

A Windows x64 add-on for the [Smooth Add-ons build](https://github.com/fursonek/smooth/pull/2465), based on [@Battataa's touch keyboard](https://github.com/fursonek/smooth/pull/2004). See [credits](NOTICE.md) and [implementation notes](ADAPTATION.md).

![Full keyboard](keyboard.png)

## Install

1. Use a build of [Smooth PR #2465](https://github.com/fursonek/smooth/pull/2465) with clock buttons and bottom docking. Under **Settings → Add-ons**, paste `https://github.com/damian5602/smooth-keyboard`, review the manifest and install it. Smooth installs the manifest only.
2. Download `SmoothKeyboard-1.0.1-windows-x64.zip` and its `.sha256` file from [the release](https://github.com/damian5602/smooth-keyboard/releases/tag/v1.0.1). Run the following in PowerShell in the download directory. Continue only if the checksum matches.

```powershell
$zip = 'SmoothKeyboard-1.0.1-windows-x64.zip'
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne (Get-Content "$zip.sha256" -Raw).Trim()) {
    throw 'Archive checksum mismatch'
}
Expand-Archive -LiteralPath $zip -DestinationPath .\SmoothKeyboard-1.0.1
```

3. Expand **Touch keyboard** and select **Open folder**. Copy `SmoothKeyboard.exe` and `SmoothKeyboard.exe.sha256` from the extracted `keyboard\bin` into the add-on’s `bin` folder. Leave the existing manifest, settings and data in place.
4. Enable the add-on. In the installed `bin` folder run `.\SmoothKeyboard.exe --listen`. The button appears next to the clock by default. Choose **Button position → Own island** for a draggable button. The settings also control the panel style, separate island style and layout.

**Quit** ends the listener attached to this profile. Start it again when you next run Smooth. Use `.\SmoothKeyboard.exe --stop` to stop only this listener. For binary updates, stop the listener and repeat the download and copy steps. Smooth checks for manifest updates separately.

## Input and privacy

The companion runs with your Windows account permissions. It sends input to the focused control. Tapping the clipboard key opens up to three recent text items from the saved Smooth clipboard history. No history is copied into the add-on folder. Run `.\SmoothKeyboard.exe --demo` to preview the keyboard without sending input or reading that history.

## Controls

Tap the keyboard icon next to the clock to open or hide the keyboard. The clock button uses the status island style. If the clock is hidden or the host lacks support, the button appears on its own island. Drag that island along the bar or right-click it to reset its position. Drag the top handle horizontally to dock left, center or right. Pull it away from the bar to float, then bring it back to dock. Swipe a docked panel toward the bottom edge to dismiss it.

Tap Shift once for uppercase, twice to lock and again to release. Hold a letter for accents or Backspace to repeat. Slide on Space to move the caret. Ctrl applies to the next key. The globe cycles layouts. Tap **123** for numbers and recent Smooth texts, then **#+=** for symbols.

![Floating keyboard with accents](floating.png)
![Settings](settings.png)

## Build and verify

Use Windows x64, Rust with the MSVC toolchain and PowerShell. Run `.\package.ps1` and then `.\test-package.ps1 -Zip .\out\SmoothKeyboard-1.0.1-windows-x64.zip -Smooth ..\smooth\target\fast\smooth.exe` with the dock-capable Smooth build. The package test uses an isolated profile and simulated input.

## Listener status

In `--listen` mode the UI loop publishes `data/keyboard.status.json` and its SHA-256 on state changes and every 30 seconds. Connected means the enabled keyboard sees its Smooth host. Connecting means it is waiting for the host. The report contains no key, target window or clipboard content. A live report includes the listener PID. A normal shutdown writes `offline` without a PID. Use the matching manifest and EXE from this release.
