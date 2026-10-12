//! Virtual radio modem (spec 8) for the twin: the same protocol the real
//! `fw-modem` speaks, byte for byte, through `beacon_core::modem_proto`.

use beacon_core::duty::DutyLedger;
use beacon_core::modem_proto::{self, ModemMsg, RejectReason, Status};
use beacon_core::params::RadioConfig;
use rand_core::Rng;

use crate::rng::{self, SimRng};

/// Firmware version the virtual modem reports.
pub const SIM_FW_VERSION: u32 = 0x00_01_00;

/// Messages the modem sends to its host (owned form).
#[derive(Clone, Debug, PartialEq)]
pub enum ModemEvent {
    Rx {
        rx_done_us: u64,
        rssi_dbm_x10: i16,
        snr_db_x10: i16,
        frame: Vec<u8>,
    },
    TxDone {
        tx_end_us: u64,
        airtime_us: u32,
    },
    TxRejected(RejectReason),
    Pong {
        token: u32,
        modem_now_us: u64,
    },
    Status(Status),
    Log {
        level: u8,
        text: String,
    },
    Hello,
}

impl ModemEvent {
    /// Wire bytes: COBS(type ‖ payload ‖ crc) ‖ 0x00.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let msg = match self {
            ModemEvent::Rx {
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                frame,
            } => ModemMsg::Rx {
                rx_done_us: *rx_done_us,
                rssi_dbm_x10: *rssi_dbm_x10,
                snr_db_x10: *snr_db_x10,
                frame,
            },
            ModemEvent::TxDone {
                tx_end_us,
                airtime_us,
            } => ModemMsg::TxDone {
                tx_end_us: *tx_end_us,
                airtime_us: *airtime_us,
            },
            ModemEvent::TxRejected(r) => ModemMsg::TxRejected { reason: *r },
            ModemEvent::Pong {
                token,
                modem_now_us,
            } => ModemMsg::Pong {
                token: *token,
                modem_now_us: *modem_now_us,
            },
            ModemEvent::Status(s) => ModemMsg::Status(*s),
            ModemEvent::Log { level, text } => ModemMsg::Log {
                level: *level,
                text,
            },
            ModemEvent::Hello => ModemMsg::Hello {
                protocol_version: modem_proto::PROTOCOL_VERSION,
                fw_version: SIM_FW_VERSION,
                radio_chip: modem_proto::RADIO_SIM,
            },
        };
        let mut buf = vec![0u8; modem_proto::MAX_ENCODED];
        match msg.encode(&mut buf) {
            Ok(n) => {
                buf.truncate(n);
                buf
            }
            Err(_) => Vec::new(),
        }
    }
}

/// A fault in force on a virtual modem (spec 11.8, ADR 0110). Either ends in
/// a reboot at `until_ms`, as `fw-modem`'s watchdog would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The radio is wedged: PING and `GET_STATUS` are still answered.
    Deaf { until_ms: u64 },
    /// The whole modem is stuck: nothing in, nothing out.
    Hang { until_ms: u64 },
}

/// Modem-side state of one virtual modem.
pub struct VirtualModem {
    pub outbox: Vec<ModemEvent>,
    pub ledger: DutyLedger,
    pub config: RadioConfig,
    pub rx_count: u32,
    pub crc_errors: u32,
    /// Scheduled or ongoing own transmissions `(start_ms, end_ms)`.
    pub scheduled: Vec<(u64, u64)>,
    /// Simulation ms of the last boot: the modem clock counts from here.
    pub boot_ms: u64,
    pub fault: Option<Fault>,
    /// Chance that each byte sent to the host has one bit flipped.
    pub garble: f64,
    rng: SimRng,
}

impl VirtualModem {
    #[must_use]
    pub fn new(config: RadioConfig, rng: SimRng) -> Self {
        Self {
            outbox: vec![ModemEvent::Hello],
            ledger: DutyLedger::hourly(100),
            config,
            rx_count: 0,
            crc_errors: 0,
            scheduled: Vec::new(),
            boot_ms: 0,
            fault: None,
            garble: 0.0,
            rng,
        }
    }

    /// Boots again as `fw-modem` does: TX queue, ledger, counters and clock
    /// gone, `station_v0` radio settings, HELLO. A garbling link stays so.
    pub fn reboot(&mut self, now_ms: u64) {
        self.outbox = vec![ModemEvent::Hello];
        self.ledger = DutyLedger::hourly(100);
        self.config = RadioConfig::station_v0();
        self.rx_count = 0;
        self.crc_errors = 0;
        self.scheduled.clear();
        self.boot_ms = now_ms;
        self.fault = None;
    }

    /// The radio hears and transmits only without a fault.
    #[must_use]
    pub fn radio_up(&self) -> bool {
        self.fault.is_none()
    }

    #[must_use]
    pub fn hung(&self) -> bool {
        matches!(self.fault, Some(Fault::Hang { .. }))
    }

    /// Simulation µs on this modem's clock.
    #[must_use]
    pub fn clock_us(&self, sim_us: u64) -> u64 {
        sim_us.saturating_sub(self.boot_ms * 1000)
    }

    /// A time on this modem's clock, in simulation ms (rounded up).
    #[must_use]
    pub fn sim_ms(&self, modem_us: u64) -> u64 {
        modem_us.saturating_add(self.boot_ms * 1000).div_ceil(1000)
    }

    /// Wire bytes for the host: the outbox encoded, then garbled.
    pub fn take_wire(&mut self) -> Vec<u8> {
        if self.hung() {
            self.outbox.clear();
            return Vec::new();
        }
        let mut out: Vec<u8> = std::mem::take(&mut self.outbox)
            .iter()
            .flat_map(ModemEvent::encode)
            .collect();
        if self.garble > 0.0 {
            for b in &mut out {
                if rng::chance(&mut self.rng, self.garble) {
                    *b ^= 1 << (self.rng.next_u64() % 8);
                }
            }
        }
        out
    }

    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "uptime in seconds fits u32 for 136 years, and airtime per hour in ms is at most 3.6e6"
    )]
    pub fn status(&self, now_ms: u64) -> Status {
        Status {
            fw_version: SIM_FW_VERSION,
            uptime_s: (now_ms.saturating_sub(self.boot_ms) / 1000) as u32,
            duty_used_ms_last_hour: (self.ledger.used_us(now_ms * 1000) / 1000) as u32,
            rx_count: self.rx_count,
            crc_error_count: self.crc_errors,
            config: self.config,
        }
    }

    #[must_use]
    pub fn busy(&self, start: u64, end: u64) -> bool {
        self.scheduled
            .iter()
            .any(|&(s, e)| crate::air::overlaps(s, e, start, end))
    }

    pub fn prune(&mut self, now_ms: u64) {
        self.scheduled.retain(|&(_, e)| e + 10_000 > now_ms);
    }
}
