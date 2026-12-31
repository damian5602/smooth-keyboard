# Smooth Keyboard

Local Windows x64 add-on based on [@Battataa's touch keyboard](https://github.com/fursonek/smooth/pull/2004). See [credits](NOTICE.md) and [implementation notes](ADAPTATION.md).

![Full keyboard](keyboard.png)

## Use

1. Verify the archive against its SHA-256 file. Extract the `keyboard` folder into the test profile's `addons` directory.
2. Run the matching local Smooth build and enable **Settings → Add-ons → Touch keyboard**. Expand the row to select **Button position → By clock** (default) or **Own island**, then set the panel style, separate island style and layout.
3. Start `addons\keyboard\bin\SmoothKeyboard.exe --listen` in the same profile. Use `--stop` to stop only this listener. Run `--demo` to preview without sending input or reading clipboard history.

Tap the keyboard icon next to the clock to open or hide the keyboard. The clock button uses the status island style. If the clock is hidden or the host lacks support, the button appears on its own island. Drag that island along the bar or right-click it to reset its position. Drag the top handle horizontally to dock left, center or right. Pull it away from the bar to float, then bring it back to dock. Swipe a docked panel toward the bottom edge to dismiss it.

Tap Shift once for uppercase, twice to lock and again to release. Hold a letter for accents or Backspace to repeat. Slide on Space to move the caret. Ctrl applies to the next key. The globe cycles layouts. Tap **123** for numbers and recent Smooth texts, then **#+=** for symbols.

![Floating keyboard with accents](floating.png)
![Settings](settings.png)

## Build and verify

Use Windows x64, Rust with the MSVC toolchain and PowerShell. Run `.\package.ps1` and then `.\test-package.ps1 -Zip .\out\SmoothKeyboard-1.0.0-windows-x64.zip -Smooth ..\smooth\target\fast\smooth.exe` with the local dock-capable host. The scripts use an isolated test profile. The repository identifier in the manifest is reserved for local testing. No remote download is required for installation.
