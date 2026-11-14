#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_ti_cc2650::debug_print::{DebugPrint, debug_print};
use embassy_ti_cc2650::{bind_interrupts, ieee802154};
use embassy_time::Timer;
use panic_probe as _;

bind_interrupts!(struct Irqs {
    RFC_PE0 => ieee802154::CPE0InterruptHandler;
    RFC_PE1 => ieee802154::CPE1InterruptHandler;
    RFC => ieee802154::HWInterruptHandler;
    RFC_CA => ieee802154::CAInterruptHandler;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_ti_cc2650::init();
    let _debug_print = DebugPrint::new(p.P_28, p.P_29);
    match ieee802154::Radio::new(p.RADIO, Irqs) {
        Ok(_) => loop {
            debug_print("OK\n".as_bytes());
            Timer::after_secs(1).await;
        },
        Err(_) => loop {
            debug_print("Y\n".as_bytes());
            Timer::after_secs(1).await;
        },
    }
}
