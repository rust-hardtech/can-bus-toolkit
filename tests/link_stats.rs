#![cfg(feature = "vcan_tests")]

use can_bus_toolkit::{
    CanAnyFrame, CanFdFrame, CanFdSocket, CanFrame, CanInterface, EmbeddedFrame, Socket, StandardId,
};
use std::time::Duration;

#[test]
fn link_stats_count_classic_and_fd_traffic() {
    let iface = CanInterface::open("vcan0").unwrap();
    let before = iface.link_stats().unwrap().unwrap();
    let rx = CanFdSocket::open("vcan0").unwrap();
    let tx = CanFdSocket::open("vcan0").unwrap();
    rx.set_read_timeout(Duration::from_secs(1)).unwrap();

    let classic = CanFrame::new(StandardId::new(0x123).unwrap(), b"ABC").unwrap();
    let fd = CanFdFrame::new(StandardId::new(0x456).unwrap(), b"0123456789AB").unwrap();
    tx.write_frame(&classic).unwrap();
    tx.write_frame(&fd).unwrap();
    let read_classic = rx.read_frame().unwrap();
    let read_fd = rx.read_frame().unwrap();
    assert!(matches!(read_classic, CanAnyFrame::Normal(_)));
    assert!(matches!(read_fd, CanAnyFrame::Fd(_)));
    assert_eq!(read_classic.data(), b"ABC");
    assert_eq!(read_fd.data(), b"0123456789AB");

    let after = iface.link_stats().unwrap().unwrap();
    println!("vcan0 before={before:?}, after={after:?}");
    assert_eq!(after.rx_packets - before.rx_packets, 2);
    assert_eq!(after.tx_packets - before.tx_packets, 2);
    assert_eq!(after.rx_bytes - before.rx_bytes, 15);
    assert_eq!(after.tx_bytes - before.tx_bytes, 15);
    assert_eq!(after.rx_errors, before.rx_errors);
    assert_eq!(after.tx_errors, before.tx_errors);
    assert_eq!(after.rx_dropped, before.rx_dropped);
    assert_eq!(after.tx_dropped, before.tx_dropped);
}
