# nsh-appicon

A Native Shell module (nshm) for the app's icon. nsh sets it once, from
`nsh.json`, and has no call that changes it. TSX imports `AppIcon` from
`nsh-appicon`.

- macOS: `AppIcon.set(image)` gives the running app's icon a picture: the Dock
  and the app switcher show it until the app quits.
- iOS and Android: `AppIcon.choose(name)` makes one of the app's alternate icons
  the one on the home screen (`null`: the app's own), and `AppIcon.chosen()` is
  the name of the one shown. The app has to be packaged with those icons, which
  `nsh-appicon-pack`, a program in this repository, does.

It works with nsh 0.10.1 and 0.11.

```sh
nsh add github:hisea/nsh-appicon
# or, in an app while developing:
nsh add --path ../nsh-appicon
```

## macOS

```tsx
import { AppIcon } from "nsh-appicon";
import light from "./light.png";

const image = new Uint8Array(await (await fetch(light.url)).arrayBuffer());
await AppIcon.set(image);
```

macOS draws the image as it is, so it needs Apple's icon shape and margin
itself. The app's own icon, which the Dock shows while the app does not run,
stays the one it was packaged with.

## iOS and Android

```tsx
await AppIcon.choose("Sunset"); // null for the app's own icon
const now = await AppIcon.chosen();
```

List the icons in `appicon.json`, beside the app's `nsh.json`. Each is a square
PNG (ideally 1024×1024) for both systems, or one per system; Android also takes
an adaptive icon's layers. A name has ASCII letters, digits, `-` and `_`.

```json
{
  "icons": {
    "Sunset": "icons/sunset.png",
    "paper-dark": {
      "ios": "icons/paper-dark.png",
      "android": { "foreground": "icons/paper-front.png", "background": "#101010" }
    }
  }
}
```

Then package the app through `nsh-appicon-pack`, with `nsh`'s own arguments:

```sh
cargo install --git https://github.com/hisea/nsh-appicon nsh-appicon-pack

nsh-appicon-pack nsh package --target ios --sign "<identity>" --profile <profile>
nsh-appicon-pack nsh package --target android
```

### iOS

iOS shows its own message after a change.

`nsh package` packs one icon and has no setting for more. It compiles that icon
with `xcrun actool`, so the program runs `nsh` with an `xcrun` of its own first
on `PATH`, which adds the alternate icons to that one call and passes every
other on. This depends on how nsh works inside, so the program looks into the
packaged app and fails when an icon is missing. It has to run on macOS.

### Android

The icons go into an Android library, `android/nsh-appicon.aar`, which the
program writes before each package. The app lists it once in its `nsh.json`:

```json
{ "android": { "libraries": ["android/nsh-appicon.aar"] } }
```

Each icon is an `<activity-alias>` of nsh's activity, `AppActivity`. Choosing one
enables its alias and disables `AppActivity`. The aliases open the app's
`schemes`, `links` and `fileTypes`, as `AppActivity` does.

- **The first change waits until the app is left.** Android closes an activity
  when it is disabled, so from the app's own icon to an alternate one the home
  screen changes once the person goes to it or to another app; the app then
  starts anew when it is next opened. `chosen()` answers with the new icon at
  once. Any other change shows immediately and leaves the app open.
- **Never take an icon out of an app people have.** Someone who chose it would
  update to an app with no icon to open it by. Keep the name, with another
  picture if need be.
- While an alternate icon is chosen, `nsh run` cannot start the app, as it names
  `AppActivity`. Choose the app's own icon first, or uninstall the app.

## Errors

A failure leaves the icon shown and rejects with one of these fixed texts:

- `the icon is not an image`
- `the app's icon cannot be changed here` (the call of the other system, or not
  the main thread)
- `the system refused the icon` (`choose`: the app was not packaged with it, or
  the system did not change it)

## Checks

```sh
cargo test                 # on macOS: sets the test process's own icon and reads it back
cargo check --target aarch64-apple-ios-sim   # the iOS calls
cargo check --target aarch64-linux-android   # the Android calls; needs the NDK's clang as the linker
cd check && nsh test       # a small TSX use of the module, with a stand-in for it
cd tool && cargo test      # the packaging program
```

`cargo test --locked` also works with the committed `Cargo.lock`.

## Dependencies

| Crate | Licence |
|---|---|
| `nsh-core` 0.10.1 to 0.11 | Apache-2.0 |
| `tokio` | MIT |
| `block2`, `objc2-ui-kit` (iOS) | MIT, or Zlib OR Apache-2.0 OR MIT |
| `nsh-platform-android`, `ndk-context` (Android) | Apache-2.0, MIT OR Apache-2.0 |
| `objc2`, `objc2-app-kit`, `objc2-foundation` (macOS) | MIT, or Zlib OR Apache-2.0 OR MIT |

## Licence

MIT; see `LICENSE`.
