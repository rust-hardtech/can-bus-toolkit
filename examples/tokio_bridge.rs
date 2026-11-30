// Example application for using Tokio through the Linux SocketCAN interface.
//
// Licensed under the MIT license:
//   <LICENSE or http://opensource.org/licenses/MIT>
// This file may not be copied, modified, or distributed except according
// to those terms.

//! A SocketCAN example using Tokio.
//!
//! This sends CAN data frames received on one interface to another.
//!

use futures_util::StreamExt;
use can_bus_toolkit::{CanFrame, Result, tokio::CanSocket};

#[tokio::main]
async fn main() -> Result<()> {
    let mut sock_rx = CanSocket::open("can0")?;
    let sock_tx = CanSocket::open("can1")?;

    while let Some(Ok(frame)) = sock_rx.next().await {
        if matches!(frame, CanFrame::Data(_)) {
            sock_tx.write_frame(frame).await?;
        }
    }

    Ok(())
}
