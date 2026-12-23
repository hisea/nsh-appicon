# nsh-appicon

A Native Shell module (nshm) for the app's icon. nsh 0.10.1 sets it once, from
`nsh.json`, and has no call that changes it. TSX imports `AppIcon` from
`nsh-appicon`.

- macOS: `AppIcon.set(image)` gives the running app's icon a picture: the Dock
  and the app switcher show it until the app quits.
- iOS: `AppIcon.chosen()` is the name of the alternate icon the system shows
  (`null` for the app's own), and `AppIcon.choose(name)` asks for another. iOS
  shows its own message after a change. The app has to be packaged with those
  alternate icons; this module does not add them (see iOS below).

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

## iOS

```tsx
await AppIcon.choose("AppIcon-Dark"); // null for the app's own icon
const now = await AppIcon.chosen();
```

`nsh package` 0.10.1 packs one icon. The alternate ones are extra `appiconset`
folders in the asset catalog that `actool` compiles, each named with
`--alternate-app-icon`. operad, the app this module was made for, does that in
[`scripts/ios-nsh.ts`](https://github.com/hisea/operad/blob/main/scripts/ios-nsh.ts).

## Errors

A failure leaves the icon shown and rejects with one of these fixed texts:

- `the icon is not an image`
- `the app's icon cannot be changed here` (the call of the other system, or not
  the main thread)
- `the system refused the icon` (iOS: `choose`)

## Checks

```sh
cargo test                 # on macOS: sets the test process's own icon and reads it back
cargo check --target aarch64-apple-ios-sim   # the iOS calls
cd check && nsh test       # a small TSX use of the module, with a stand-in for it
```

`cargo test --locked` also works with the committed `Cargo.lock`.

## Dependencies

| Crate | Licence |
|---|---|
| `nsh-core` 0.10 | Apache-2.0 |
| `tokio` | MIT |
| `block2`, `objc2-ui-kit` (iOS) | MIT, or Zlib OR Apache-2.0 OR MIT |
| `objc2`, `objc2-app-kit`, `objc2-foundation` (macOS) | MIT, or Zlib OR Apache-2.0 OR MIT |

## Licence

MIT; see `LICENSE`.
