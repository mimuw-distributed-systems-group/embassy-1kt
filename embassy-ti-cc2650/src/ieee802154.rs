use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::ops::Deref;
use core::ops::DerefMut;
use core::ptr::read_volatile;

use embassy_hal_internal::Peri;
use embassy_sync::pubsub::SendDynPublisher;

use crate::chip::peripherals::RADIO;
use crate::driverlib;
use crate::interrupt;
use crate::pac;

/// RF_CPE0 interrupt handler.
pub struct CPE0InterruptHandler {}

/// RF_CPE1 interrupt handler.
pub struct CPE1InterruptHandler {}

/// RF_HW interrupt handler.
pub struct HWInterruptHandler {}

/// RF_CMD_ACK interrupt handler.
pub struct CAInterruptHandler {}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_PE0> for CPE0InterruptHandler {
    unsafe fn on_interrupt() {
        driverlib::RFCAckIntClear();
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_PE1> for CPE1InterruptHandler {
    unsafe fn on_interrupt() {
        driverlib::RFCAckIntClear();
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC> for HWInterruptHandler {
    unsafe fn on_interrupt() {
        driverlib::RFCAckIntClear();
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_CA> for CAInterruptHandler {
    unsafe fn on_interrupt() {
        driverlib::RFCAckIntClear();
    }
}

pub(crate) trait SealedInstance {
    fn state() -> &'static State;
}

pub(crate) struct State {}

pub(crate) struct SyncUnsafeCell<T: ?Sized> {
    value: UnsafeCell<T>,
}

unsafe impl<T: ?Sized> Sync for SyncUnsafeCell<T> {}

impl<T> SyncUnsafeCell<T> {
    pub(crate) const fn new(value: T) -> SyncUnsafeCell<T> {
        Self {
            value: UnsafeCell::new(value),
        }
    }

    pub(crate) fn get(&self) -> *mut T {
        self.value.get()
    }
}

/* Overrides for IEEE 802.15.4, differential mode */
/* Taken from Contiki-NG radio driver */
static IEEE_OVERRIDES: SyncUnsafeCell<[u32; 11]> = SyncUnsafeCell::new([
    0x00354038, /* Synth: Set RTRIM (POTAILRESTRIM) to 5 */
    0x4001402D, /* Synth: Correct CKVD latency setting (address) */
    0x00608402, /* Synth: Correct CKVD latency setting (value) */
    //  0x4001405D, /* Synth: Set ANADIV DIV_BIAS_MODE to PG1 (address) */
    //  0x1801F800, /* Synth: Set ANADIV DIV_BIAS_MODE to PG1 (value) */
    0x000784A3, /* Synth: Set FREF = 3.43 MHz (24 MHz / 7) */
    0xA47E0583, /* Synth: Set loop bandwidth after lock to 80 kHz (K2) */
    0xEAE00603, /* Synth: Set loop bandwidth after lock to 80 kHz (K3, LSB) */
    0x00010623, /* Synth: Set loop bandwidth after lock to 80 kHz (K3, MSB) */
    0x002B50DC, /* Adjust AGC DC filter */
    0x05000243, /* Increase synth programming timeout */
    0x002082C3, /* Increase synth programming timeout */
    0xFFFFFFFF, /* End of override list */
]);

/* TX Power dBm lookup table - values from SmartRF Studio */
#[derive(Clone, Copy)]
pub(super) struct PowerOutputConfig {
    pub(super) dbm: i8,
    pub(super) tx_power: u16, /* Value for the CMD_RADIO_SETUP.txPower field */
}

static OUTPUT_POWER: [PowerOutputConfig; 13] = [
    PowerOutputConfig {
        dbm: 5,
        tx_power: 0x9330,
    },
    PowerOutputConfig {
        dbm: 4,
        tx_power: 0x9324,
    },
    PowerOutputConfig {
        dbm: 3,
        tx_power: 0x5a1c,
    },
    PowerOutputConfig {
        dbm: 2,
        tx_power: 0x4e18,
    },
    PowerOutputConfig {
        dbm: 1,
        tx_power: 0x4214,
    },
    PowerOutputConfig {
        dbm: 0,
        tx_power: 0x3161,
    },
    PowerOutputConfig {
        dbm: -3,
        tx_power: 0x2558,
    },
    PowerOutputConfig {
        dbm: -6,
        tx_power: 0x1d52,
    },
    PowerOutputConfig {
        dbm: -9,
        tx_power: 0x194e,
    },
    PowerOutputConfig {
        dbm: -12,
        tx_power: 0x144b,
    },
    PowerOutputConfig {
        dbm: -15,
        tx_power: 0x0ccb,
    },
    PowerOutputConfig {
        dbm: -18,
        tx_power: 0x0cc9,
    },
    PowerOutputConfig {
        dbm: -21,
        tx_power: 0x0cc7,
    },
];

/// This is Radio Operation Command.
impl driverlib::rfc_CMD_SYNC_START_RAT_t {
    pub(crate) fn new() -> Self {
        Self {
            commandNo: driverlib::CMD_SYNC_START_RAT as u16,
            status: 0u16,
            pNextOp: core::ptr::null_mut(),
            startTime: 0,
            startTrigger: driverlib::rfc_CMD_SYNC_START_RAT_s__bindgen_ty_1 {
                _bitfield_1: driverlib::rfc_CMD_SYNC_START_RAT_s__bindgen_ty_1::new_bitfield_1(
                    driverlib::TRIG_NOW as u8,
                    0,
                    0,
                    0,
                ),
                ..Default::default()
            },
            condition: driverlib::rfc_CMD_SYNC_START_RAT_s__bindgen_ty_2 {
                _bitfield_1: driverlib::rfc_CMD_SYNC_START_RAT_s__bindgen_ty_2::new_bitfield_1(
                    driverlib::COND_NEVER as u8,
                    0,
                ),
                ..Default::default()
            },
            __dummy0: 0, // Unused fields per TI-TRM
            rat0: 0,
        }
    }
}
/// This is Radio Operation Command.
impl driverlib::rfc_CMD_RADIO_SETUP_s {
    pub(crate) fn new(tx_power: u16) -> Self {
        Self {
            commandNo: driverlib::CMD_RADIO_SETUP as u16,
            status: 0u16,
            pNextOp: core::ptr::null_mut(),
            startTime: 0,
            startTrigger: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_1 {
                _bitfield_1: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_1::new_bitfield_1(
                    driverlib::TRIG_NOW as u8,
                    0,
                    0,
                    0,
                ),
                ..Default::default()
            },
            condition: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_2 {
                _bitfield_1: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_2::new_bitfield_1(
                    driverlib::COND_NEVER as u8,
                    0,
                ),
                ..Default::default()
            },
            mode: 0x01, // IEEE 802.15.4
            __dummy0: 0,
            config: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_3 {
                _bitfield_1: driverlib::rfc_CMD_RADIO_SETUP_s__bindgen_ty_3::new_bitfield_1(
                    0x0, // differential mode
                    0,   // internal bias
                    0x0, // Always write analog config - won't hurt, sometimes redundant.
                    0x0, // Power up frequency synthesizer.
                ),
                ..Default::default()
            },
            txPower: tx_power,
            pRegOverride: unsafe { (*IEEE_OVERRIDES.get()).as_mut_ptr() },
        }
    }
}

const fn direct_command(cmd_id: u32) -> u32 {
    (cmd_id << 16) | 1
}

const fn direct_command_two_bytes(cmd_id: u32, arg: u32) -> u32 {
    ((cmd_id) << 16) | ((arg) & 0xFFFC) | 1
}

const RF_CMDSTA_REG_VAL_MASK: u32 = 0xFF;
const RF_CORE_RADIO_OP_MASKED_STATUS: u32 = 0x0C00;
const RF_CORE_RADIO_OP_MASKED_STATUS_DONE: u32 = 0x0400;
const RF_CORE_RADIO_OP_MASKED_STATUS_DONE_OK: u32 = 0x0400;
const RF_CMD0: u32 = 0x0607;

const ENABLED_RADIO_IRQS: u32 = driverlib::IRQ_COMMAND_DONE
    | driverlib::IRQ_LAST_COMMAND_DONE
    | driverlib::IRQ_FG_COMMAND_DONE
    | driverlib::IRQ_LAST_FG_COMMAND_DONE
    | driverlib::IRQ_TX_DONE
    | driverlib::IRQ_TX_ACK
    | driverlib::IRQ_TX_CTRL
    | driverlib::IRQ_TX_CTRL_ACK
    | driverlib::IRQ_TX_CTRL_ACK_ACK
    | driverlib::IRQ_TX_RETRANS
    | driverlib::IRQ_TX_ENTRY_DONE
    | driverlib::IRQ_TX_BUFFER_CHANGED
    | driverlib::IRQ_RX_OK
    | driverlib::IRQ_RX_NOK
    | driverlib::IRQ_RX_IGNORED
    | driverlib::IRQ_RX_EMPTY
    | driverlib::IRQ_RX_CTRL
    | driverlib::IRQ_RX_CTRL_ACK
    | driverlib::IRQ_RX_BUF_FULL
    | driverlib::IRQ_RX_ENTRY_DONE
    | driverlib::IRQ_RX_DATA_WRITTEN
    | driverlib::IRQ_RX_N_DATA_WRITTEN
    | driverlib::IRQ_RX_N_DATA_WRITTEN
    | driverlib::IRQ_RX_ABORTED
    | driverlib::IRQ_INTERNAL_ERROR;

const TX_IRQS: u32 = driverlib::IRQ_FG_COMMAND_DONE
    | driverlib::IRQ_LAST_FG_COMMAND_DONE
    | driverlib::IRQ_TX_DONE
    | driverlib::IRQ_TX_ACK
    | driverlib::IRQ_TX_CTRL
    | driverlib::IRQ_TX_CTRL_ACK
    | driverlib::IRQ_TX_CTRL_ACK_ACK
    | driverlib::IRQ_TX_RETRANS
    | driverlib::IRQ_TX_ENTRY_DONE
    | driverlib::IRQ_TX_BUFFER_CHANGED;

pub enum Error {
    IllegalPointer,
    UnknownCommand,
    UnknownDirCommand,
    ContextError,
    SchedulingError,
    ParError,
    QueueError,
    QueueBusy,
}

fn get_cmdsta_val(cmdsta: u32) -> u32 {
    cmdsta & RF_CMDSTA_REG_VAL_MASK
}

fn get_cmdsta_error(cmdsta: u32) -> Error {
    match cmdsta {
        driverlib::CMDSTA_IllegalPointer => Error::IllegalPointer,
        driverlib::CMDSTA_UnknownCommand => Error::UnknownCommand,
        driverlib::CMDSTA_UnknownDirCommand => Error::UnknownDirCommand,
        driverlib::CMDSTA_ContextError => Error::ContextError,
        driverlib::CMDSTA_SchedulingError => Error::SchedulingError,
        driverlib::CMDSTA_ParError => Error::ParError,
        driverlib::CMDSTA_QueueError => Error::QueueError,
        driverlib::CMDSTA_QueueBusy => Error::QueueBusy,
        _ => panic!(),
    }
}

pub struct Radio<'a> {
    _p: PhantomData<&'a ()>,
}

impl<'a> Radio<'a> {
    fn rf_core_powerup() -> u32 {
        unsafe {
            // Disable and clear all CPE interrupt sources.
            driverlib::RFCCpeIntDisable(0xFFFFFFFF);
            driverlib::RFCCpeIntClear(0xFFFFFFFF);
            driverlib::IntPendClear(pac::interrupt::RFC_PE0 as u32);
            driverlib::IntPendClear(pac::interrupt::RFC_PE1 as u32);

            driverlib::RFCClockEnable();
            // Enable necessary clocks.
            pac::RFC_PWR.PWMCLKEN().modify(|w| {
                w.set_RFC(true);
                w.set_CPE(true);
                w.set_CPERAM(true);
                w.set_MDM(true);
                w.set_MDMRAM(true);
                w.set_RFE(true);
                w.set_RFERAM(true);
                w.set_RAT(true);
                w.set_PHA(true);
                w.set_FSCA(true);
            });

            /* Turn on additional clocks on boot */
            driverlib::RFCAckIntClear();
            /*pac::RFC_DBELL.CMDR().write(|w| {
                w.set_CMD(direct_command_two_bytes(
                    RF_CMD0,
                    driverlib::RFC_PWR_PWMCLKEN_MDMRAM | driverlib::RFC_PWR_PWMCLKEN_RFERAM,
                ))
            });*/

            // Ping Radio to see if it works.
            Radio::rf_ping()
        }
    }

    fn rf_core_rat_powerup() -> bool {
        let mut powerup_cmd = driverlib::rfc_CMD_SYNC_START_RAT_t::new();
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        unsafe {
            if !driverlib::PRCMRfReady() {
                return false;
            }
        }
        pac::RFC_DBELL
            .CMDR()
            .write(|w| w.set_CMD((&raw mut powerup_cmd) as u32));
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        unsafe {
            while read_volatile(&raw const powerup_cmd.status) as u32 & RF_CORE_RADIO_OP_MASKED_STATUS
                != RF_CORE_RADIO_OP_MASKED_STATUS_DONE
            {
                driverlib::RFCAckIntClear();
            }
        }
        powerup_cmd.status as u32 & RF_CORE_RADIO_OP_MASKED_STATUS == RF_CORE_RADIO_OP_MASKED_STATUS_DONE_OK
    }

    fn rf_ping() -> u32 {
        let cmd = direct_command(driverlib::CMD_PING);
        // Wait for the CMDR to be ready.
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        pac::RFC_DBELL.CMDR().write(|w| w.set_CMD(cmd));
        // Wait for the ping to be processed.
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        get_cmdsta_val(pac::RFC_DBELL.CMDSTA().read().STAT())
    }

    fn setup_interrupts() {
        // TX_IRQS get CPE1 IRQ, the rest (read set plus internal error) get CPE0 irq.
        pac::RFC_DBELL.RFCPEISL().write(|w| w.0 = TX_IRQS);
        unsafe {
            driverlib::RFCCpeIntEnable(ENABLED_RADIO_IRQS);

            driverlib::IntPendClear(pac::interrupt::RFC_PE0 as u32);
            driverlib::IntPendClear(pac::interrupt::RFC_PE1 as u32);
            driverlib::IntEnable(pac::interrupt::RFC_PE0 as u32);
            driverlib::IntEnable(pac::interrupt::RFC_PE1 as u32);
        };
    }

    fn setup_radio() -> bool {
        let mut setup_cmd = driverlib::rfc_CMD_RADIO_SETUP_t::new(OUTPUT_POWER[0].tx_power);
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        pac::RFC_DBELL.CMDR().write(|w| w.set_CMD((&raw mut setup_cmd) as u32));
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        unsafe {
            while read_volatile(&raw const setup_cmd.status) as u32 & RF_CORE_RADIO_OP_MASKED_STATUS
                != RF_CORE_RADIO_OP_MASKED_STATUS_DONE
            {
                driverlib::RFCAckIntClear();
            }
        }
        setup_cmd.status as u32 & RF_CORE_RADIO_OP_MASKED_STATUS == RF_CORE_RADIO_OP_MASKED_STATUS_DONE_OK
    }

    pub fn new(
        _radio: Peri<'a, RADIO>,
        _irq: impl interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE0, CPE0InterruptHandler>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE1, CPE1InterruptHandler>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC, HWInterruptHandler>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC_CA, CAInterruptHandler>
        + 'a,
    ) -> Result<Self, Error> {
        let clocks = driverlib::AUX_WUC_OSCCTRL_CLOCK | driverlib::AUX_WUC_SMPH_CLOCK;
        unsafe {
            driverlib::AONWUCAuxWakeupEvent(driverlib::AONWUC_AUX_WAKEUP);
            while driverlib::AONWUCPowerStatusGet() & driverlib::AONWUC_AUX_POWER_ON == 0 {}

            driverlib::AUXWUCClockEnable(clocks);
            while driverlib::AUXWUCClockStatus(clocks) != driverlib::AUX_WUC_CLOCK_READY {}

            driverlib::OSCHF_TurnOnXosc();
            driverlib::OSCHF_AttemptToSwitchToXosc();
        };
        let cmdsta = Radio::rf_core_powerup();
        if cmdsta != driverlib::CMDSTA_Done {
            return Err(get_cmdsta_error(cmdsta));
        }
        if !Radio::rf_core_rat_powerup() {
            return Err(Error::ContextError);
        }

        Radio::setup_interrupts();

        if !Radio::setup_radio() {
            return Err(Error::ContextError);
        }
        Ok(Self { _p: PhantomData })
    }
}
