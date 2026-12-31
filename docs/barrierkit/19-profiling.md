# 19. Profiling

**Goal:** measure how long each frame of a BarrierKit app takes and which
step uses the time.
**Scope:** on Linux, from building the app with the `tracy` feature to
reading the zones of a frame in the [Tracy](https://github.com/wolfpld/tracy)
viewer. What a frame does is in [18](18-platform.md#the-frame).
**Reader:** whoever looks for why an app is slow, or checks that a change
makes it faster.
**Input:** an app whose `main` calls `bk::init_tracing()`, which exists only
with the `tracy` feature.
**Output:** a Tracy trace with one frame per draw and its zones.

## Steps

1. Enter the dev shell: `nix develop`. It provides the `tracy` viewer.
2. Build and run the app in release with the feature:

   ```sh
   cargo run --release --features bk/tracy -p <app>
   ```

3. In another dev-shell terminal, run `tracy` and connect to the app in its
   list.
4. Use the app. The client records only while a viewer is connected.
5. Read the zones of each frame ([table](#zones)).

## `init_tracing`

`bk::init_tracing()` installs the global `tracing` subscriber. Call it once,
at the start of `main`.

| Layer | Filter |
|---|---|
| Text log on stdout (`tracing_subscriber::fmt`) | `RUST_LOG` as `target=level` directives; `info` when unset or invalid |
| `tracing_tracy::TracyLayer` | None: it gets every span |

`RUST_LOG` is a `tracing_subscriber::filter::Targets` list, such as
`info,bk::resize=debug`; span-field filters are not supported. The zones are
`trace` spans, so without a subscriber they cost almost nothing.

## Zones

| Zone | Measures | Code |
|---|---|---|
| `draw` | One surface's whole frame | `platform/linux/surface.rs` |
| `acquire` | The wait for the next swapchain image | `platform/linux/surface.rs` |
| `layout` | Layout and the `on_sized` reactions | `platform/linux/surface.rs` |
| `render` | Recording the Skia commands for the whole tree | `platform/linux/surface.rs` |
| `material` | A `media::Material` that the kit paints itself: its opaque fill when the compositor does not compose its blur | `glass.rs` |
| `present` | Submitting to the GPU and presenting | `platform/linux/surface.rs` |

After `present`, the runner sends a Tracy frame mark when a viewer is
connected. The zones of `platform/linux/surface.rs` and the frame marks come only from
the Wayland runner.

## How to read a frame

- `render` is CPU time. GPU time shows up as waiting in `acquire` and
  `present`.
- Each draw records the whole tree, so `render` grows with the tree, not with
  the change.
- A still window draws nothing. Frames in a still window mean a state or an
  animation keeps asking for redraws.
- Every surface has its own `draw`: a popup or a second window adds frame
  marks to the same trace.
- `material` appears inside `render` only when the frame paints a `Material`
  that the compositor does not compose.

For timings without the viewer, the `bk::resize` target logs each configure,
each draw and its present time (`swap_us`) per surface:

```sh
RUST_LOG=info,bk::resize=debug cargo run --release --features bk/tracy -p <app>
```

## Tracy version

The viewer and the client must speak the same protocol version.

| Side | Version | Where it is fixed |
|---|---|---|
| Viewer | Tracy 0.13.1 | nixpkgs in `flake.lock` (`tracy`) |
| Client | `tracy-client` 0.18.4 + `tracy-client-sys` 0.28.0 (Tracy 0.13.1) | `Cargo.lock` |

If you update one side, update the other in the same commit, with the version
that `./dev.sh check` expects of `tracy-client-sys`.

Next: [20. Glossary](20-glossary.md).
