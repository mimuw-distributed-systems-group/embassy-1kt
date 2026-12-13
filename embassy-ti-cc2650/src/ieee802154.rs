use crate::chip::interrupt::typelevel::Interrupt;
use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ptr::read_volatile;
use core::sync::atomic::AtomicU16;
use core::sync::atomic::Ordering;
use embassy_hal_internal::Peri;
use embassy_hal_internal::PeripheralType;
use embassy_sync::waitqueue::AtomicWaker;
use static_cell::ConstStaticCell;
use static_cell::StaticCell;
use xarxa::wire::Ieee802154Address;
use xarxa::wire::Ieee802154FrameType;
use xarxa::wire::Ieee802154FrameVersion;
use xarxa::wire::Ieee802154Pan;
use xarxa::wire::Ieee802154Repr;

use crate::chip::peripherals::RADIO;
use crate::driverlib;
use crate::interrupt;
use crate::pac;

/// RF_CPE0 interrupt handler.
pub struct CPE0InterruptHandler<RADIO> {
    _phantom: PhantomData<RADIO>,
}

/// RF_CPE1 interrupt handler.
pub struct CPE1InterruptHandler<RADIO> {
    _phantom: PhantomData<RADIO>,
}

/// RF_HW interrupt handler.
pub struct HWInterruptHandler<RADIO> {
    _phantom: PhantomData<RADIO>,
}

/// RF_CMD_ACK interrupt handler.
pub struct CAInterruptHandler<RADIO> {
    _phantom: PhantomData<RADIO>,
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_PE0> for CPE0InterruptHandler<RADIO> {
    unsafe fn on_interrupt() {
        let s = RADIO::state();
        let rx_irqs = unsafe { driverlib::RFCCpeIntGetAndClear(RX_IRQS) };
        if rx_irqs & driverlib::IRQ_RX_ENTRY_DONE != 0 {
            let curr_queue_size = s.queue_size.load(Ordering::SeqCst);
            if curr_queue_size < MSG_COUNT as u16 {
                s.queue_size.store(curr_queue_size + 1, Ordering::SeqCst);
            }
            s.waker.wake();
        }
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_PE1> for CPE1InterruptHandler<RADIO> {
    unsafe fn on_interrupt() {
        let _tx_irqs = unsafe {
            driverlib::RFCCpeIntGetAndClear(TX_IRQS);
        };
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC> for HWInterruptHandler<RADIO> {
    unsafe fn on_interrupt() {
        unsafe {
            driverlib::RFCAckIntClear();
        };
    }
}

impl interrupt::typelevel::Handler<interrupt::typelevel::RFC_CA> for CAInterruptHandler<RADIO> {
    unsafe fn on_interrupt() {
        unsafe {
            driverlib::RFCAckIntClear();
        };
    }
}

pub(crate) struct State {
    pub(crate) waker: AtomicWaker,
    pub(crate) queue_size: AtomicU16,
}

impl State {
    pub(crate) const fn new() -> Self {
        Self {
            waker: AtomicWaker::new(),
            queue_size: AtomicU16::new(0),
        }
    }
}

pub(crate) trait SealedInstance {
    fn state() -> &'static State;
}

/// RADIO peripheral instance.
#[allow(private_bounds)]
pub trait Instance: SealedInstance + PeripheralType + 'static + Send {}

macro_rules! impl_rfc {
    ($type:ident, $pac_type:ident) => {
        impl crate::ieee802154::SealedInstance for peripherals::$type {
            fn state() -> &'static crate::ieee802154::State {
                static STATE: crate::ieee802154::State = crate::ieee802154::State::new();
                &STATE
            }
        }
        impl crate::ieee802154::Instance for peripherals::$type {}
    };
}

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
impl driverlib::rfc_CMD_SYNC_START_RAT_s {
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

impl driverlib::dataQueue_t {
    pub(crate) fn new(curr_entry: *mut u8) -> Self {
        Self {
            pCurrEntry: curr_entry,
            pLastEntry: core::ptr::null_mut(),
        }
    }
}

/// This is Radio Operation Command.
impl driverlib::rfc_CMD_IEEE_TX_s {
    pub(crate) fn new(payload: *mut u8, payload_len: u8) -> Self {
        Self {
            commandNo: driverlib::CMD_IEEE_TX as u16,
            status: 0u16,
            pNextOp: core::ptr::null_mut(),
            startTime: 0,
            startTrigger: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_1 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_1::new_bitfield_1(
                    driverlib::TRIG_NOW as u8,
                    0,
                    0,
                    0,
                ),
                ..Default::default()
            },
            condition: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_2 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_2::new_bitfield_1(driverlib::COND_NEVER as u8, 0),
                ..Default::default()
            },
            txOpt: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_3 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_TX_s__bindgen_ty_3::new_bitfield_1(0, 0, 0),
                ..Default::default()
            },
            payloadLen: payload_len,
            pPayload: payload,
            timeStamp: 0,
        }
    }
}

/// This is Radio Operation Command.
impl driverlib::rfc_CMD_IEEE_RX_s {
    pub(crate) fn new(
        channel: u8,
        pan: u16,
        addr: u16,
        addr_long: u64,
        rx_queue: *mut driverlib::dataQueue_t,
        rx_result: *mut driverlib::rfc_ieeeRxOutput_s,
    ) -> Self {
        Self {
            commandNo: driverlib::CMD_IEEE_RX as u16,
            status: 0u16,
            pNextOp: core::ptr::null_mut(),
            startTime: 0,
            startTrigger: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_1 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_1::new_bitfield_1(
                    driverlib::TRIG_NOW as u8,
                    0,
                    0,
                    0,
                ),
                ..Default::default()
            },
            condition: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_2 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_2::new_bitfield_1(driverlib::COND_NEVER as u8, 0),
                ..Default::default()
            },
            channel,
            rxConfig: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_3 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_3::new_bitfield_1(0, 0, 1, 0, 0, 0, 0, 0),
                //_bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_3::new_bitfield_1(1, 0, 1, 0, 0, 0, 0, 0),
                ..Default::default()
            },
            pRxQ: rx_queue,
            pOutput: rx_result,
            frameFiltOpt: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_4 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_4::new_bitfield_1(
                    0, 0, 1, 0, 0, 0, 0, 0, 3, 0, 0, 0,
                ),
                ..Default::default()
            },
            frameTypes: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_5 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_5::new_bitfield_1(1, 1, 1, 1, 1, 1, 1, 1),
                ..Default::default()
            },
            ccaOpt: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_6 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_6::new_bitfield_1(1, 1, 1, 1, 0, 3),
                ..Default::default()
            },
            ccaRssiThr: 0xA6_u8 as i8,
            __dummy0: 0,
            numExtEntries: 0,
            numShortEntries: 0,
            pExtEntryList: core::ptr::null_mut(),
            pShortEntryList: core::ptr::null_mut(),
            localExtAddr: addr_long,
            localShortAddr: addr,
            localPanID: pan,
            __dummy1: 0,
            __dummy2: 0,
            endTrigger: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_7 {
                _bitfield_1: driverlib::rfc_CMD_IEEE_RX_s__bindgen_ty_7::new_bitfield_1(
                    driverlib::TRIG_NEVER as u8,
                    0,
                    0,
                    0,
                ),
                ..Default::default()
            },
            endTime: 0,
        }
    }
}

impl driverlib::rfc_dataEntryPointer_s {
    pub(crate) fn new(data: *mut u8, next_entry: *mut u8) -> Self {
        Self {
            pNextEntry: next_entry,
            status: 0u8,
            config: driverlib::rfc_dataEntryPointer_s__bindgen_ty_1 {
                _bitfield_align_1: Default::default(),
                _bitfield_1: driverlib::rfc_dataEntryPointer_s__bindgen_ty_1::new_bitfield_1(
                    2u8,
                    // u16 is the type of the field, but little endian allows us
                    // to ignore the more significant byte.
                    1, 0,
                ),
            },
            length: MSG_BUFFER_SIZE as u16,
            pData: data,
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
const RF_CORE_RADIO_OP_STATUS_ACTIVE: u32 = 0x0002;
const RF_CORE_RADIO_OP_MASKED_STATUS_DONE_OK: u32 = 0x0400;
const RF_CMD0: u32 = 0x0607;

const ENABLED_RADIO_IRQS: u32 = //driverlib::IRQ_COMMAND_DONE
    //| driverlib::IRQ_LAST_COMMAND_DONE
    //driverlib::IRQ_FG_COMMAND_DONE
    // | driverlib::IRQ_LAST_FG_COMMAND_DONE
    /* | driverlib::IRQ_TX_DONE
    | driverlib::IRQ_TX_ACK
    | driverlib::IRQ_TX_CTRL
    | driverlib::IRQ_TX_CTRL_ACK
    | driverlib::IRQ_TX_ENTRY_DONE
    | driverlib::IRQ_TX_BUFFER_CHANGED*/
    driverlib::IRQ_RX_ENTRY_DONE | driverlib::IRQ_INTERNAL_ERROR;

const RX_IRQS: u32 = driverlib::IRQ_RX_ENTRY_DONE | driverlib::IRQ_INTERNAL_ERROR;

const TX_IRQS: u32 = driverlib::IRQ_FG_COMMAND_DONE
    | driverlib::IRQ_LAST_FG_COMMAND_DONE
    | driverlib::IRQ_TX_DONE
    | driverlib::IRQ_TX_ACK
    | driverlib::IRQ_TX_CTRL
    | driverlib::IRQ_TX_CTRL_ACK
    | driverlib::IRQ_TX_ENTRY_DONE
    | driverlib::IRQ_TX_BUFFER_CHANGED;

#[derive(Debug)]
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

const MSG_COUNT: usize = 5;
const MSG_BUFFER_SIZE: usize = 127;

static RX_QUEUE: SyncUnsafeCell<[MaybeUninit<driverlib::rfc_dataEntryPointer_s>; MSG_COUNT]> =
    SyncUnsafeCell::new([MaybeUninit::zeroed(); MSG_COUNT]);

//static RX_QUEUE: SyncUnsafeCell<[u8; MSG_COUNT * ENTRY_POINTER_SIZE]> =
//    SyncUnsafeCell::new([0u8; MSG_COUNT * ENTRY_POINTER_SIZE]);

static RX_QUEUE_DATA: SyncUnsafeCell<[u8; MSG_COUNT * MSG_BUFFER_SIZE]> =
    SyncUnsafeCell::new([0u8; MSG_COUNT * MSG_BUFFER_SIZE]);

static TX_BUFF: ConstStaticCell<[u8; 125]> = ConstStaticCell::new([0u8; 125]);

pub struct Radio<'a> {
    queue: &'static UnsafeCell<driverlib::dataQueue_t>,
    rx_status: &'static UnsafeCell<driverlib::rfc_ieeeRxOutput_s>,
    rx_cmd_buf: UnsafeCell<driverlib::rfc_CMD_IEEE_RX_s>,
    tx_buf: &'static mut [u8; 125],
    state: &'static State,
    channel: u8,
    pan: u16,
    addr_short: u16,
    addr_long: u64,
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
            pac::RFC_DBELL.CMDR().write(|w| {
                w.set_CMD(direct_command_two_bytes(
                    RF_CMD0,
                    driverlib::RFC_PWR_PWMCLKEN_MDMRAM | driverlib::RFC_PWR_PWMCLKEN_RFERAM,
                ))
            });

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

            interrupt::typelevel::RFC_PE0::enable();
            interrupt::typelevel::RFC_PE1::enable();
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

    fn init_data_entries() {
        let base = RX_QUEUE.get().cast::<driverlib::rfc_dataEntryPointer_s>();
        let data = RX_QUEUE_DATA.get().cast::<u8>();
        for idx in 0..MSG_COUNT {
            unsafe {
                base.add(idx).write(driverlib::rfc_dataEntryPointer_s::new(
                    data.add(idx * MSG_BUFFER_SIZE),
                    base.add((idx + 1) % MSG_COUNT).cast(),
                ));
            }
        }
    }

    pub fn new(
        channel: u8,
        pan: u16,
        addr_short: u16,
        addr_long: u64,
        _radio: Peri<'a, RADIO>,
        _irq: impl interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE0, CPE0InterruptHandler<RADIO>>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC_PE1, CPE1InterruptHandler<RADIO>>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC, HWInterruptHandler<RADIO>>
        + interrupt::typelevel::Binding<interrupt::typelevel::RFC_CA, CAInterruptHandler<RADIO>>
        + 'a,
    ) -> Result<Self, Error> {
        let clocks = driverlib::AUX_WUC_OSCCTRL_CLOCK | driverlib::AUX_WUC_SMPH_CLOCK;
        unsafe {
            driverlib::AONWUCAuxWakeupEvent(driverlib::AONWUC_AUX_WAKEUP);
            while driverlib::AONWUCPowerStatusGet() & driverlib::AONWUC_AUX_POWER_ON == 0 {}

            driverlib::AUXWUCClockEnable(clocks);
            while driverlib::AUXWUCClockStatus(clocks) != driverlib::AUX_WUC_CLOCK_READY {}

            driverlib::OSCHF_TurnOnXosc();
            while !driverlib::OSCHF_AttemptToSwitchToXosc() {}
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

        Self::init_data_entries();

        static QUEUE: StaticCell<UnsafeCell<driverlib::dataQueue_t>> = StaticCell::new();
        let queue_ref = QUEUE.init(UnsafeCell::new(driverlib::dataQueue_t::new(
            RX_QUEUE.get().cast::<u8>(),
        )));

        static RX_STATUS: StaticCell<UnsafeCell<driverlib::rfc_ieeeRxOutput_s>> = StaticCell::new();
        let rx_status_ref = RX_STATUS.init(UnsafeCell::new(driverlib::rfc_ieeeRxOutput_s::default()));

        let rx_cmd = driverlib::rfc_CMD_IEEE_RX_s::new(
            channel,
            pan,
            addr_short,
            addr_long,
            queue_ref.get(),
            rx_status_ref.get(),
        );
        Ok(Self {
            queue: queue_ref,
            rx_status: rx_status_ref,
            rx_cmd_buf: UnsafeCell::new(rx_cmd),
            tx_buf: TX_BUFF.take(),
            state: RADIO::state(),
            channel,
            pan,
            addr_short,
            addr_long,
            _p: PhantomData,
        })
    }

    pub fn rx(&mut self) {
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        pac::RFC_DBELL
            .CMDR()
            .write(|w| w.set_CMD((self.rx_cmd_buf.get()) as u32));
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        unsafe {
            while read_volatile(&raw const (*self.rx_cmd_buf.get()).status) as u32 != RF_CORE_RADIO_OP_STATUS_ACTIVE {
                driverlib::RFCAckIntClear();
            }
        }
    }

    pub fn tx(&mut self, data: &[u8], dest_pan: Ieee802154Pan, dest_addr: Ieee802154Address) -> bool {
        let mac_header = Ieee802154Repr {
            frame_type: Ieee802154FrameType::Data,
            security_enabled: false,
            frame_pending: false,
            ack_request: false,
            sequence_number: None,
            pan_id_compression: false,
            frame_version: Ieee802154FrameVersion::Ieee802154,
            dst_pan_id: Some(dest_pan),
            dst_addr: Some(dest_addr),
            src_pan_id: Some(Ieee802154Pan(self.pan)),
            src_addr: Some(Ieee802154Address::Extended(self.addr_long.to_le_bytes())),
        };
        mac_header.emit(self.tx_buf);
        let msg_len = mac_header.buffer_len() + data.len();
        self.tx_buf[mac_header.buffer_len()..msg_len].copy_from_slice(data);

        let mut tx_cmd = driverlib::rfc_CMD_IEEE_TX_s::new(self.tx_buf.as_mut_ptr(), msg_len as u8);
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        pac::RFC_DBELL.CMDR().write(|w| w.set_CMD((&raw mut tx_cmd) as u32));
        while pac::RFC_DBELL.CMDR().read().0 != 0 {}
        unsafe {
            driverlib::RFCAckIntClear();
        };
        unsafe {
            while read_volatile(&raw const tx_cmd.status) as u32 & RF_CORE_RADIO_OP_MASKED_STATUS
                != RF_CORE_RADIO_OP_MASKED_STATUS_DONE
            {
                driverlib::RFCAckIntClear();
            }
        }
        tx_cmd.status as u32 & RF_CORE_RADIO_OP_MASKED_STATUS == RF_CORE_RADIO_OP_MASKED_STATUS_DONE_OK
    }
}

pub(crate) use impl_rfc;
