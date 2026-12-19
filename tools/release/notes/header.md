Windows (`.zip`), macOS on Apple Silicon (`.dmg`) and Steam Deck / Linux x86_64 (`.AppImage`). **No game files are included:** the first start (on Windows, the setup step) recompiles the game on your own computer from your own `Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa`.

- **Windows:** unzip, run `red-prepare.exe --ipa=<your .ipa>`, then `red-run.exe game`.
- **macOS:** drag the app to Applications and open it; it asks for your `.ipa`. It needs Apple's Command Line Tools (`xcode-select --install`). The app isn't notarized: the first time, click **Open Anyway** in System Settings > Privacy & Security.
- **Steam Deck / Linux:** in Desktop Mode, make the AppImage executable (Properties > Permissions) and open it; it asks for your `.ipa`.

Each package carries the file for [RecompLauncher](https://recomplauncher.com) (on macOS use the `-macos-arm64.zip`). See the README for features, test status and controls.
