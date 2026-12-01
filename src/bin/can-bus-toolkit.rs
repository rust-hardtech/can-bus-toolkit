//! Simple CLI tool to run basic CAN bus functionality from the Linux
//! command line, similar to 'can-utils'.

use anyhow::{Result, anyhow};
use can_bus_toolkit::{CanCtrlMode, CanInterface};
use clap::{ArgAction, ArgMatches, Command, arg, value_parser};
use std::process;

// Make the app version the same as the package.
const VERSION: &str = env!("CARGO_PKG_VERSION");

// --------------------------------------------------------------------------

/// Process the 'iface' subcommand.
///
/// Set parameters on the interface, or bring it up or down.
#[cfg(feature = "netlink")]
fn iface_cmd(iface_name: &str, opts: &ArgMatches) -> Result<()> {
    // Add an interface such as vcan
    if let Some(sub_opts) = opts.subcommand_matches("add") {
        let idx = sub_opts.get_one::<u32>("num").copied();
        let typ = sub_opts.get_one::<String>("type").unwrap();
        println!("Add {} idx: {:?}, type: {}", iface_name, idx, typ);
        CanInterface::create(iface_name, idx, typ)?;
        return Ok(());
    }

    // All other commands act on an existing interface
    let iface = CanInterface::open(iface_name)?;

    if let Some(_sub_opts) = opts.subcommand_matches("up") {
        iface.bring_up()?;
    } else if let Some(_sub_opts) = opts.subcommand_matches("down") {
        iface.bring_down()?;
    } else if let Some(sub_opts) = opts.subcommand_matches("bitrate") {
        let bitrate = *sub_opts.get_one::<u32>("bitrate").unwrap();
        iface.set_bitrate(bitrate, None)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("dbitrate") {
        let dbitrate = *sub_opts.get_one::<u32>("dbitrate").unwrap();
        iface.set_data_bitrate(dbitrate, None)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("loopback") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::Loopback, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("listen-only") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::ListenOnly, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("triple-sampling") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::TripleSampling, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("one-shot") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::OneShot, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("berr-reporting") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::BerrReporting, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("fd") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::Fd, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("fd-non-iso") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::NonIso, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("presume-ack") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::PresumeAck, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("cc-len8-dlc") {
        let on = sub_opts.get_one::<String>("on").unwrap() == "on";
        iface.set_ctrlmode(CanCtrlMode::CcLen8Dlc, on)?;
    } else if let Some(sub_opts) = opts.subcommand_matches("restart-ms") {
        let ms = *sub_opts.get_one::<u32>("ms").unwrap();
        iface.set_restart_ms(ms)?;
    } else if let Some(_sub_opts) = opts.subcommand_matches("restart") {
        iface.restart()?;
    } else if let Some(_sub_opts) = opts.subcommand_matches("delete") {
        if let Err((_iface, err)) = iface.delete() {
            return Err(err.into());
        }
    } else if let Some(_sub_opts) = opts.subcommand_matches("details") {
        let details = iface.details()?;
        println!("{:?}", details);
    } else {
        return Err(anyhow!("Unimplemented 'iface' subcommand"));
    }
    Ok(())
}

#[cfg(not(feature = "netlink"))]
fn iface_cmd(_iface_name: &str, _opts: &ArgMatches) -> Result<()> {
    Err(anyhow!(
        "The 'netlink' feature is required to configure an interface."
    ))
}

#[cfg(feature = "dump")]
fn parse_capture_id(value: &str) -> std::result::Result<can_bus_toolkit::CanId, String> {
    use can_bus_toolkit::CanId;

    let id = if value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        match value.len() {
            3 => u16::from_str_radix(value, 16)
                .ok()
                .and_then(CanId::standard),
            8 => u32::from_str_radix(value, 16)
                .ok()
                .and_then(CanId::extended),
            _ => None,
        }
    } else {
        None
    };

    id.ok_or_else(|| "expected a hex CAN ID from 000 to 7FF or 00000000 to 1FFFFFFF".to_owned())
}

#[cfg(feature = "dump")]
fn capture_cmd(iface_name: &str, opts: &ArgMatches) -> Result<()> {
    use can_bus_toolkit::{
        CanAddr, CanFdSocket, CanFilter, CanId, CanSocket, Socket, SocketOptions,
        dump::CanDumpRecord,
    };
    use std::{
        io::{self, Write},
        os::fd::OwnedFd,
        time::UNIX_EPOCH,
    };

    let mut filters = Vec::new();
    if let Some(ids) = opts.get_many::<CanId>("data-id") {
        filters.extend(ids.copied().map(CanFilter::exact_data));
    }
    if let Some(ids) = opts.get_many::<CanId>("remote-id") {
        filters.extend(ids.copied().map(CanFilter::exact_remote));
    }

    let address = CanAddr::from_iface(iface_name)
        .map_err(|err| anyhow!("Failed to open CAN interface {iface_name}: {err}"))?;
    let raw_socket = socket2::Socket::new_raw(
        socket2::Domain::from(libc::AF_CAN),
        socket2::Type::RAW,
        Some(socket2::Protocol::from(libc::CAN_RAW)),
    )?;
    let socket = CanFdSocket::try_from(CanSocket::from(OwnedFd::from(raw_socket)))?;
    if !filters.is_empty() {
        socket.set_filters(&filters)?;
    }
    // Configure the socket before bind so every queued frame matches the
    // requested filters and carries a receive timestamp.
    socket.set_recv_timestamp(true)?;
    socket
        .as_raw_socket()
        .bind(&address.into())
        .map_err(|err| anyhow!("Failed to open CAN interface {iface_name}: {err}"))?;
    let mut output = io::stdout().lock();
    let mut remaining = opts.get_one::<u64>("count").copied();

    while remaining != Some(0) {
        let (frame, timestamp) = match socket.read_frame_with_timestamp() {
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        let t_us = u64::try_from(timestamp.duration_since(UNIX_EPOCH)?.as_micros())?;
        let record = CanDumpRecord {
            t_us,
            device: iface_name.to_owned(),
            frame,
            direction: None,
        };
        if let Err(err) = writeln!(output, "{record}").and_then(|()| output.flush()) {
            if err.kind() == io::ErrorKind::BrokenPipe && remaining.is_none() {
                return Ok(());
            }
            return Err(err.into());
        }
        if let Some(count) = &mut remaining {
            *count -= 1;
        }
    }
    Ok(())
}

// --------------------------------------------------------------------------

fn main() {
    let opts = Command::new(env!("CARGO_BIN_NAME"))
        .version(VERSION)
        .about("Command line tool to interact with the CAN bus on Linux")
        .disable_help_flag(true)
        .arg(
            arg!(--help "Print help information")
                .short('?')
                .action(ArgAction::Help)
                .global(true),
        )
        .arg(
            arg!(<iface> "The CAN interface to use, like 'can0', 'vcan0', etc")
                .required(true)
                .index(1),
        )
        .subcommand(
            Command::new("iface")
                .about("Get/set parameters on the CAN interface")
                .arg(
                    arg!(--help "Print help information")
                        .short('?')
                        .action(ArgAction::Help)
                        .global(true),
                )
                .subcommand(Command::new("up").about("Bring the interface up"))
                .subcommand(Command::new("down").about("Bring the interface down"))
                .subcommand(
                    Command::new("bitrate")
                        .about("Set the bit rate on the interface")
                        .arg(
                            arg!(<bitrate> "The bit rate (in Hz)")
                                .required(true)
                                .value_parser(value_parser!(u32)),
                        ),
                )
                .subcommand(
                    Command::new("dbitrate")
                        .about("Set the data bit rate on the interface")
                        .arg(
                            arg!(<dbitrate> "The data bit rate (in Hz)")
                                .required(true)
                                .value_parser(value_parser!(u32)),
                        ),
                )
                .subcommand(
                    Command::new("loopback")
                        .about("Put the interface into loopback mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("listen-only")
                        .about("Put the interface into listen-only mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("triple-sampling")
                        .about("Put the interface into triple sampling mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("one-shot")
                        .about("Put the interface into one-shot mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("berr-reporting")
                        .about("Put the interface into BERR reporting mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("fd")
                        .about("Put the interface into FD mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("fd-non-iso")
                        .about("Put the interface into non-ISO FD mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("presume-ack")
                        .about("Put the interface into presume ACK mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("cc-len8-dlc")
                        .about("Put the interface into classic CAN DLC mode")
                        .arg(
                            arg!(<on> "Enable/disable mode")
                                .required(true)
                                .value_parser(["on", "off"]),
                        ),
                )
                .subcommand(
                    Command::new("restart-ms")
                        .about("Set the automatic restart delay time (in ms)")
                        .arg(
                            arg!(<ms> "The automatic restart delay time (in ms)")
                                .required(true)
                                .value_parser(value_parser!(u32)),
                        ),
                )
                .subcommand(Command::new("restart").about("Restart the interface"))
                .subcommand(
                    Command::new("add")
                        .about("Create and add a new CAN interface")
                        .arg(
                            arg!(<num> "The kernel interface index to request; omit to let the kernel assign one")
                                .required(false)
                                .value_parser(value_parser!(u32)),
                        )
                        .arg(
                            arg!(<type> "The interface type (i.e. vcan', etc)")
                                .required(false)
                                .default_value("vcan"),
                        ),
                )
                .subcommand(Command::new("delete").about("Delete the interface"))
                .subcommand(Command::new("details").about("Get details about the interface")),
        );

    #[cfg(feature = "dump")]
    let opts = opts.subcommand(
        Command::new("capture")
            .about("Capture CAN traffic to stdout in candump log format")
            .arg(
                arg!(--count <N> "Stop after recording N frames")
                    .value_parser(value_parser!(u64).range(1..)),
            )
            .arg(
                arg!(--"data-id" <HEX> "Include Classical CAN and CAN FD data by hex ID")
                    .action(ArgAction::Append)
                    .value_parser(parse_capture_id),
            )
            .arg(
                arg!(--"remote-id" <HEX> "Include Classical CAN remote requests by hex ID")
                    .action(ArgAction::Append)
                    .value_parser(parse_capture_id),
            ),
    );
    let opts = opts.get_matches();

    let iface_name = opts.get_one::<String>("iface").unwrap();

    let res = match opts.subcommand() {
        Some(("iface", sub_opts)) => iface_cmd(iface_name, sub_opts),
        #[cfg(feature = "dump")]
        Some(("capture", sub_opts)) => capture_cmd(iface_name, sub_opts),
        _ => Err(anyhow!("Need to specify a subcommand (-? for help).")),
    };

    if let Err(err) = res {
        eprintln!("{}", err);
        process::exit(1);
    }
}

#[cfg(all(test, feature = "dump"))]
mod tests {
    use super::parse_capture_id;
    use can_bus_toolkit::CanId;

    #[test]
    fn capture_ids_preserve_identifier_width() {
        for (value, expected) in [
            ("000", CanId::standard(0)),
            ("123", CanId::standard(0x123)),
            ("7ff", CanId::standard(0x7ff)),
            ("00000123", CanId::extended(0x123)),
            ("1FFFFFFF", CanId::extended(0x1fff_ffff)),
        ] {
            assert_eq!(parse_capture_id(value).ok(), expected, "{value}");
        }
    }

    #[test]
    fn capture_ids_reject_wrong_width_or_range() {
        for value in ["12", "0001", "800", "20000000", "0x1", "+12", "12z"] {
            assert!(parse_capture_id(value).is_err(), "{value}");
        }
    }
}
