# internkim-app

The internkim apps for iOS, Android, macOS, Windows and Linux. Each is a Tauri
shell around the web app at `https://intern.kim`, so the screens come from
[internkim](https://github.com/yeomyeonggeori/internkim) and this repository
holds what runs on the device: the shell, its native plugins, the widgets and
the tools that build and sign a release.

## Layout

| path | holds |
| --- | --- |
| `src-tauri/` | the Tauri project, its plugins, and the generated Xcode and Gradle projects under `gen/` |
| `app-shell/` | the page the shell shows before the web app loads |
| `attendance-widget/` | the attendance widget, as a Tauri plugin and an Android module |
| `sender-notification/` | Android notification code |
| `android/` | the Gradle root the Android modules build under |
| `tools/` | `ship-tauri-ios`, `ship-tauri-macos`, `ship-tauri-android` and `ship-testflight`, and what they call |

## Building

```bash
cargo tauri build --target aarch64-apple-darwin --bundles app --no-sign
android/gradlew -p android :attendance-widget:testDebugUnitTest :sender-notification:compileDebugJavaWithJavac
```

The Mac build bundles agent-desktop and agent-browser, and the browser station
with the Moli it drives, which `tools/prepare-agent-desktop` places first. The
station comes from the internkim release `internal/desktop/browser-station-release`
names. `tools/ship-tauri-ios --help`, `tools/ship-tauri-macos --help`,
`tools/ship-tauri-android --help` and `tools/ship-testflight --help` say what a
signed release needs.

## Files shared with internkim

`internal/desktop/commands.json` (internkim's `internal/commandline/commands.json`),
`assets/internkim.square.png` and `tests/fixtures/attendance-today-cases.json`
are copies. internkim owns them
and carries the test that fails when a copy here differs.
