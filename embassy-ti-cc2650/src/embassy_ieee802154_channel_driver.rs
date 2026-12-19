use crate::{
    chip::peripherals::RADIO,
    ieee802154::{
        self, CAInterruptHandler, CPE0InterruptHandler, CPE1InterruptHandler, HWInterruptHandler, MSG_BUFFER_SIZE,
        MacConfig, Radio,
    },
    interrupt,
};
use embassy_futures::select::{Either, select};
use embassy_hal_internal::Peri;
use embassy_net_driver_channel::{self as ch};
use xarxa::driver::PacketBuf;

/// embassy-net device for the driver.
pub type Device<'d> = embassy_net_driver_channel::Device<'d>;

/// Internal state for the embassy-net driver.
pub struct State<const N_RX: usize, const N_TX: usize> {
    ch_state: ch::State<N_RX, N_TX>,
}

impl<const N_RX: usize, const N_TX: usize> State<N_RX, N_TX> {
    /// Create a new `State`.
    pub const fn new() -> Self {
        Self {
            ch_state: ch::State::new(),
        }
    }
}

pub struct Runner<'a> {
    radio: ieee802154::Radio<'a>,
    ch: ch::Runner<'a>,
}

impl<'a> Runner<'a> {
    pub async fn run(mut self) -> ! {
        let (state_chan, mut rx_chan, mut tx_chan) = self.ch.split();
        loop {
            match select(
                async {
                    // ... the chip signaling an interrupt, indicating a packet is available to receive
                    self.radio.wait_for_packet().await;
                    // *AND* there being room in the rx queue...
                    rx_chan.rx_ready().await;
                },
                // ... or a packet to send appearing, i.e. embassy-net wants to send a packet
                tx_chan.tx(),
            )
            .await
            {
                Either::First(()) => {
                    // a packet is ready to be received!
                    let mut buf = PacketBuf::try_new().unwrap();
                    let n = receive_packet(&mut buf).await;
                    buf.set_len(n);
                    rx_chan.rx(buf).await;
                }
                Either::Second(buf) => {
                    // a packet is ready to be sent!
                    send_packet_over_spi(&buf).await;
                }
            }
        }
    }
}

pub async fn new<'a, const N_RX: usize, const N_TX: usize>(
    mac_config: MacConfig,
    radio: Peri<'a, RADIO>,
    irq: impl interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE0, CPE0InterruptHandler<RADIO>>
    + interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE1, CPE1InterruptHandler<RADIO>>
    + interrupt::typelevel::Binding<interrupt::typelevel::RFC, HWInterruptHandler<RADIO>>
    + interrupt::typelevel::Binding<interrupt::typelevel::RFC_CA, CAInterruptHandler<RADIO>>
    + 'a,
    state: &'a mut State<N_RX, N_TX>,
) -> Result<(Device<'a>, Runner<'a>), ieee802154::Error> {
    let radio = Radio::new(mac_config, radio, irq)?;

    let (runner, device) = ch::new(
        &mut state.ch_state,
        ch::driver::HardwareAddress::Ieee802154(mac_config.addr_long.to_le_bytes()),
        MSG_BUFFER_SIZE - 2,
    );
    Ok((device, Runner { ch: runner, radio }))
}
