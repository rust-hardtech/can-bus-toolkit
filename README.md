# CAN Bus Toolkit

CAN Bus Toolkit is a Rust library and command-line utility for working with Classical CAN and CAN FD on Linux. It uses the kernel's [SocketCAN interface](https://docs.kernel.org/networking/can.html) to send and receive frames, filter by identifier, inspect controller errors, and read available receive timestamps. The crate also includes candump log parsing and optional asynchronous sockets for Tokio or smol.

## Build and run locally

Use Linux and Rust 1.89 or newer. To build the library and see the optional interface utility's commands, run:

```sh
cargo build
cargo run --features utils --bin can-bus-toolkit -- --help
```

A neighboring Rust project can depend on this checkout with the following Cargo entry:

```toml
[dependencies]
can-bus-toolkit = { path = "../can-bus-toolkit" }
```

Cargo uses the package name `can-bus-toolkit`. Rust code imports it as `can_bus_toolkit`, for example `use can_bus_toolkit::{CanSocket, Socket};`. Generate the API reference with `cargo doc --no-deps --open`.

## Try CAN FD on a virtual interface

On a Linux host with the `vcan` kernel driver and `iproute2`, create `vcan0` once with `sudo ./scripts/vcan.sh`. If `vcan0` is already up with an MTU of 72, reuse it. In one terminal, start the receiver:

```sh
cargo run --example can_recvfd -- vcan0
```

In another terminal, send the sample frame:

```sh
cargo run --example fd_send -- vcan0
```

The receiver should show a frame with identifier `0x100` and a 12-byte payload. Use Ctrl+C to stop listening. To receive Classical CAN with timestamps, use `cargo run --example can_recvts -- vcan0`.

When listening on all interfaces with `Socket::open_iface(0)`, use
`Socket::read_frame_with_metadata()` to get the source interface index and
available timestamps alongside each frame.

## Connect to a physical CAN bus

Use a Linux-supported CAN adapter or controller and its network interface name, often `can0`. Match the bus's nominal bitrate, wiring and termination. For FD traffic, the controller and other participating nodes must support the bus's CAN FD configuration, including the data bitrate when bitrate switching is used. The [Classical CAN setup script](scripts/can.sh) and [CAN FD setup script](scripts/canfd.sh) take the interface and bitrate settings as arguments. Read the configured link state with `ip -details link show can0` before opening it.

The virtual interface covers kernel socket I/O and software handling of frames. Use a physical controller and bus to verify adapter support, hardware timestamps, timing, arbitration, termination and electrical error behavior.

## Save CAN traffic to a log

Capture three frames from an interface that is already up and save the output
in candump log format.

```sh
cargo run --features utils --bin can-bus-toolkit -- vcan0 capture --count 3 > capture.log
```

Omit `--count` to capture until Ctrl+C. Each record includes the kernel's
software receive timestamp and the interface name, and can be read with
`dump::Reader`. Capture supports Classical CAN data frames, remote frames
and CAN FD. With default features disabled, enable `utils,dump`.

Use `--data-id` for Classical CAN or CAN FD data and `--remote-id` for
Classical CAN remote requests. Use three hex digits for standard IDs and
eight for extended IDs. Repeat or combine the options to capture frames
matching any of the selected IDs and frame types. `--count` counts recorded
frames.

```sh
cargo run --features utils --bin can-bus-toolkit -- vcan0 capture \
  --data-id 123 --remote-id 00000123 --count 3
```

## Verify changes

- `cargo test` runs the default unit and integration suites.
- `cargo test --features vcan_tests --test cansocket` exercises frame I/O with `vcan0` up.
- On a compatible FD controller, `CAN_BUS_TOOLKIT_FD_IFACE=can0 cargo test --test cansocket hw_ -- --nocapture` checks controller attributes. These tests use netlink and require a kernel that reports the supported controller modes.

Default features include netlink configuration and candump parsing. Additional features enable serde support, Tokio or smol, and interface discovery through `udev`. Interface discovery requires the system's libudev development package.

## License

Licensed under the [MIT License](LICENSE).
