#![cfg(feature = "vcan_tests")]

use std::time::Duration;

use can_bus_toolkit::{
    CanAnyFrame, CanFdFrame, CanFdSocket, CanFilter, CanFrame, EmbeddedFrame, ExtendedId, Frame,
    IoErrorKind, Socket, SocketOptions, StandardId, id::CAN_SFF_MASK,
};
use serial_test::serial;

#[test]
#[serial]
fn vcan_filter_acceptance_matrix() {
    let interface = "vcan0";
    let standard = StandardId::new(0x123).unwrap();
    let extended = ExtendedId::new(0x123).unwrap();
    let same_low_bits = ExtendedId::new(0x1000_0123).unwrap();
    let adjacent = StandardId::new(0x124).unwrap();
    let frames = [
        CanFrame::new(standard, &[0xa1]).unwrap().into(),
        CanFrame::new(extended, &[0xb2]).unwrap().into(),
        CanFrame::new_remote(standard, 1).unwrap().into(),
        CanFrame::new_remote(extended, 2).unwrap().into(),
        CanFrame::new(same_low_bits, &[0xc3]).unwrap().into(),
        CanFrame::new(adjacent, &[0xd4]).unwrap().into(),
        CanFdFrame::new(standard, &[0x33; 12]).unwrap().into(),
        CanFdFrame::new(extended, &[0x44; 12]).unwrap().into(),
    ];

    let raw = CanFilter::new(0x123, CAN_SFF_MASK);
    let cases: [(&str, Option<CanFilter>, &[usize]); 6] = [
        ("unfiltered", None, &[0, 1, 2, 3, 4, 5, 6, 7]),
        ("raw lower 11 bits", Some(raw), &[0, 1, 2, 3, 4, 6, 7]),
        (
            "standard data",
            Some(CanFilter::exact_data(standard)),
            &[0, 6],
        ),
        (
            "extended data",
            Some(CanFilter::exact_data(extended)),
            &[1, 7],
        ),
        (
            "standard remote",
            Some(CanFilter::exact_remote(standard)),
            &[2],
        ),
        (
            "extended remote",
            Some(CanFilter::exact_remote(extended)),
            &[3],
        ),
    ];
    let receivers = cases.map(|(_, filter, _)| {
        let socket = CanFdSocket::open(interface).unwrap();
        if let Some(filter) = filter {
            socket.set_filters(&[filter]).unwrap();
        }
        socket
    });

    let sender = CanFdSocket::open(interface).unwrap();
    for frame in &frames {
        sender.write_frame(frame).unwrap();
    }

    for ((label, _, expected), socket) in cases.into_iter().zip(receivers) {
        let mut observed = Vec::new();
        for &index in expected {
            let actual = socket.read_frame_timeout(Duration::from_secs(1)).unwrap();
            let wanted: &CanAnyFrame = &frames[index];
            assert_eq!(actual.id_word(), wanted.id_word(), "{label}");
            assert_eq!(actual.dlc(), wanted.dlc(), "{label}");
            assert_eq!(actual.data(), wanted.data(), "{label}");
            assert_eq!(
                matches!(actual, CanAnyFrame::Fd(_)),
                matches!(wanted, CanAnyFrame::Fd(_)),
                "{label}"
            );
            observed.push(format!("{actual:X}"));
        }
        println!("{label}: {observed:?}");
        let extra = socket.read_frame_timeout(Duration::from_millis(30));
        assert_eq!(extra.unwrap_err().kind(), IoErrorKind::TimedOut, "{label}");
    }
}
