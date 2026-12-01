## What's new
- **Fixed: Fade while typing faded dolls when you only clicked a window.** Now only actual typing fades them. Clicking, scrolling, and shortcuts like Alt+Tab don't.

### New in 0.6.0
- **New action: Hop.** Dolls crouch on the beat and jump up in an arc. Pick it under Dolls → Motion → Action, or for a single doll. "Hop height" sets how high they go.
- **Undo.** Press Ctrl+Z (⌘Z on Mac) to undo any change, including deleting a doll, and Ctrl+Shift+Z or Ctrl+Y to redo. There are also undo/redo buttons next to the tabs, and an "Undo" button appears right after you delete something.
- **Fade while typing (Windows, pet mode).** While you type, dolls over the window you're typing in fade out so you can see your text. They come back 4 seconds after you stop. Turn it on or off in Display.
- **Better sound detection.** Quiet hi-hats under a loud bass line are now picked up, and a singer's vibrato no longer makes dolls twitch.
- **Tidier Dolls tab.** The motion settings fold away under "Motion", only the sliders for the actions you use are shown, and the selected doll's settings stay visible at the bottom.
- **Fixed:** switching between pet and wallpaper mode no longer moves the line.

## Install
**Windows:** if you already have 0.4.0 or later, the app offers this update by itself. Otherwise download **PlushBounce_…_x64-setup.exe** below and run it. Your existing dolls and settings are kept.
Windows may show "Windows protected your PC" because the app is not code-signed. Click **More info → Run anyway**.

**macOS:** download **PlushBounce_…_aarch64.dmg** (Apple Silicon: M1 and later) or **PlushBounce_…_x64.dmg** (Intel Macs), open it, and drag PlushBounce into Applications.
The app is not notarized by Apple, so the first time you open it macOS blocks it. Open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**. When asked, allow PlushBounce to record system audio — that is how it hears the music.
So that future updates can install from inside the app, run this once in Terminal after moving the app to Applications:
```
xattr -dr com.apple.quarantine /Applications/PlushBounce.app
```
If an update fails with "Read-only file system", quit PlushBounce, run the command above, and open it again.

## Requirements
- Windows 10/11 (x64) with the WebView2 runtime (already on Windows 11; the installer fetches it if missing)
- macOS 14.2 or later
