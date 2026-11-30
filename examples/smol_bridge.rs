// Example application for using smol through the Linux SocketCAN interface.
//
// Licensed under the MIT license:
//   <LICENSE or http://opensource.org/licenses/MIT>
// This file may not be copied, modified, or distributed except according
// to those terms.

//! A SocketCAN example using smol.
//!
//! This sends CAN data frames received on one interface to another.
//!

use can_bus_toolkit::{CanFrame, Error, Result, smol::CanSocket};

fn main() -> Result<()> {
    smol::block_on(async {
        let sock_rx = CanSocket::open("can0")?;
        let sock_tx = CanSocket::open("can1")?;

        loop {
            let frame = sock_rx.read_frame().await?;
            if matches!(frame, CanFrame::Data(_)) {
                sock_tx.write_frame(&frame).await?;
            }
        }

        #[allow(unreachable_code)]
        Ok::<(), Error>(())
    })
}
