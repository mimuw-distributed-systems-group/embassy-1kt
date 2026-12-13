#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_ti_cc2650::chip::peripherals;
use embassy_ti_cc2650::debug_print::{DebugPrint, debug_print};
use embassy_ti_cc2650::{bind_interrupts, ieee802154};
use embassy_time::Timer;
use panic_probe as _;

bind_interrupts!(struct Irqs {
    RFC_PE0 => ieee802154::CPE0InterruptHandler<peripherals::RADIO>;
    RFC_PE1 => ieee802154::CPE1InterruptHandler<peripherals::RADIO>;
    RFC => ieee802154::HWInterruptHandler<peripherals::RADIO>;
    RFC_CA => ieee802154::CAInterruptHandler<peripherals::RADIO>;
});

const PAN: u16 = 0xcafe;
const CHANNEL: u8 = 25;
const ADDR_SHORT: u16 = 0xdaed;
const ADDR_LONG: u64 = 0xdaed_daed;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_ti_cc2650::init();
    let _debug_print = DebugPrint::new(p.P_28, p.P_29);

    let mut radio = ieee802154::Radio::new(CHANNEL, PAN, ADDR_SHORT, ADDR_LONG, p.RADIO, Irqs).unwrap();
    Timer::after_secs(2).await;

    radio.rx();

    loop {
        debug_print("OK\n".as_bytes());
        Timer::after_secs(2).await;
    }
}
