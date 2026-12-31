# Differences from Smooth PR #2004

The original button lived inside the clock. This version uses a separate 54 × 40 island, a 15-unit keyboard glyph and a dedicated focus-free panel. The island respects Smooth scaling and motion. It looks for free space next to Smooth and the VPN island. It contributes no Pill or notch cards.

The full keyboard uses the original 1180-unit width limit. Compact docking uses up to 580 units and floating mode uses up to 560. The local Smooth build accepts a dock request for a visible standalone add-on running from its own profile bin directory. It measures the window, verifies the profile and reserves the extra height only where normal taskbar reservation is enabled. Trial mode moves the bar without changing the Windows work area. Earlier hosts leave the keyboard above the bar.

The panel sends Unicode and virtual keys with Smooth's input marker. It checks the foreground window and focused child before sending each batch. Secure desktops and higher-integrity apps can reject input. The paste strip reads the last saved Smooth stash, including Windows-protected profiles, only on request. Unsaved changes can take time to appear. No history is copied into the add-on folder.

The listener watches directory and window events while closed. It does not poll keyboard state in the background. Disabling the add-on hides both windows. Quit stops the attached process. The executable starts separately because Smooth does not run code from a manifest.
