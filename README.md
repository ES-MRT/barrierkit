# BarrierKit

![BarrierKit, the application toolkit of Malaysia Compositor](docs/barrierkit/assets/brand/barrierkit-banner.svg)

BarrierKit is a Rust UI toolkit with SwiftUI's and AppKit's names and look. It
builds native-looking Mac apps on Apple silicon, ports SwiftUI apps, and is
the toolkit of [Malaysia](https://github.com/ES-MRT/malaysia) on Linux.

The compositor, not the app, draws every blur and glass. An app declares a
material and where it goes; on macOS AppKit composes it
(`NSGlassEffectView`, `NSVisualEffectView`), and on Linux any Wayland
compositor that implements the `limitless` protocols does. The kit draws only
the content over the glass. The reasons are in
[ADR 0118](docs/decisions.md#0118--on-macos-appkit-composes-every-blur-and-glass-and-swiftui-is-the-reference).

## Build

On macOS you need Xcode's command line tools and `rustup`:

```sh
cargo run -p bk --example hello_world
./dev.sh check
```

On Linux, run the same commands inside `nix develop`. Details are in
[Platform](docs/barrierkit/18-platform.md#build-and-check-on-macos).

## Demos

[ES-MRT/demos](https://github.com/ES-MRT/demos) has two apps with the same
pages: [BK-Demo](https://github.com/ES-MRT/demos/tree/main/bk-demo), built with
the kit, and [Swift Demo](https://github.com/ES-MRT/demos/tree/main/swift-demo),
its SwiftUI reference. [The pages](https://github.com/ES-MRT/demos/blob/main/docs/PAGES.md)
shows each one in both.

## Crates

The five crates are in [What is BarrierKit](docs/barrierkit/01-what-is-barrierkit.md#the-crates).

## Documentation

- [The documentation index](docs/barrierkit/README.md); start with
  [Your first app](docs/barrierkit/02-first-app.md).
- [Examples](docs/barrierkit/examples/README.md): 87 programs with a picture and how
  each one works.
- [Glossary](docs/barrierkit/20-glossary.md): each SwiftUI and AppKit name and
  its BarrierKit name.
- [Port a SwiftUI app](scripts/swift-to-bk/README.md) with `swift-to-bk`.
- [Tools for AI agents](docs/barrierkit/ai-tools.md): write, draw in Figma and audit
  an app with an agent.
- [Decisions](docs/decisions.md).

License: MIT
