//! Pseudo-terminals and serial framing for the twin (spec 11.4) and the
//! host-side tools (`rib-cli`, the HIL bridge).

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use beacon_core::modem_proto::{self, Deframer, HostMsg, ModemMsg};
use beacon_core::params::RadioConfig;
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::termios::{SetArg, cfmakeraw, tcgetattr, tcsetattr};

/// One pty pair: the twin keeps the master, hosts open `path`.
pub struct Pty {
    pub master: File,
    /// Held open so the master never sees a hang-up when hosts come and go.
    _slave: OwnedFd,
    pub path: PathBuf,
}

fn set_raw(fd: impl AsFd) -> Result<(), String> {
    let mut t = tcgetattr(&fd).map_err(|e| format!("tcgetattr: {e}"))?;
    cfmakeraw(&mut t);
    tcsetattr(&fd, SetArg::TCSANOW, &t).map_err(|e| format!("tcsetattr: {e}"))
}

fn set_nonblocking(fd: impl AsFd) -> Result<(), String> {
    let flags = fcntl(&fd, FcntlArg::F_GETFL).map_err(|e| e.to_string())?;
    let flags = OFlag::from_bits_truncate(flags) | OFlag::O_NONBLOCK;
    fcntl(&fd, FcntlArg::F_SETFL(flags)).map_err(|e| e.to_string())?;
    Ok(())
}

impl Pty {
    /// Opens a raw pty pair. Writes to the master never block: like a USB
    /// CDC device with no host attached, output is dropped when nobody reads.
    ///
    /// # Errors
    ///
    /// Fails when the pty pair cannot be opened or configured.
    pub fn open() -> Result<Self, String> {
        let p = nix::pty::openpty(None, None).map_err(|e| format!("openpty: {e}"))?;
        set_raw(&p.slave)?;
        let path = nix::unistd::ttyname(&p.slave).map_err(|e| format!("ttyname: {e}"))?;
        set_nonblocking(&p.master)?;
        Ok(Self {
            master: File::from(p.master),
            _slave: p.slave,
            path,
        })
    }

    /// Writes `bytes`, dropping what does not fit (no host draining).
    pub fn write_lossy(&mut self, bytes: &[u8]) -> usize {
        let mut done = 0;
        while done < bytes.len() {
            match self.master.write(&bytes[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        done
    }

    /// A second handle on the master for a reader thread.
    ///
    /// # Errors
    ///
    /// Fails when the master cannot be duplicated.
    pub fn reader(&self) -> Result<File, String> {
        self.master.try_clone().map_err(|e| e.to_string())
    }
}

/// Opens a serial device or pty slave as a host would, in raw mode.
///
/// # Errors
///
/// Fails when the device cannot be opened or put in raw mode.
pub fn open_serial(path: &Path) -> Result<File, String> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    set_raw(&f)?;
    Ok(f)
}

/// Owned form of a host → modem message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostOwned {
    Config(RadioConfig),
    Tx { tx_at_us: u64, frame: Vec<u8> },
    Ping { token: u32 },
    GetStatus,
}

impl HostOwned {
    #[must_use]
    pub fn from_msg(m: &HostMsg<'_>) -> Self {
        match *m {
            HostMsg::Config(c) => HostOwned::Config(c),
            HostMsg::Tx { tx_at_us, frame } => HostOwned::Tx {
                tx_at_us,
                frame: frame.to_vec(),
            },
            HostMsg::Ping { token } => HostOwned::Ping { token },
            HostMsg::GetStatus => HostOwned::GetStatus,
        }
    }

    #[must_use]
    pub fn as_msg(&self) -> HostMsg<'_> {
        match self {
            HostOwned::Config(c) => HostMsg::Config(*c),
            HostOwned::Tx { tx_at_us, frame } => HostMsg::Tx {
                tx_at_us: *tx_at_us,
                frame,
            },
            HostOwned::Ping { token } => HostMsg::Ping { token: *token },
            HostOwned::GetStatus => HostMsg::GetStatus,
        }
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut buf = vec![0u8; modem_proto::MAX_ENCODED];
        match self.as_msg().encode(&mut buf) {
            Ok(n) => {
                buf.truncate(n);
                buf
            }
            Err(_) => Vec::new(),
        }
    }
}

/// Owned form of a modem → host message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModemOwned {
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
    TxRejected(modem_proto::RejectReason),
    Pong {
        token: u32,
        modem_now_us: u64,
    },
    Status(modem_proto::Status),
    Log {
        level: u8,
        text: String,
    },
    Hello {
        protocol_version: u8,
        fw_version: u32,
        radio_chip: u8,
    },
}

impl ModemOwned {
    #[must_use]
    pub fn from_msg(m: &ModemMsg<'_>) -> Self {
        match *m {
            ModemMsg::Rx {
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                frame,
            } => ModemOwned::Rx {
                rx_done_us,
                rssi_dbm_x10,
                snr_db_x10,
                frame: frame.to_vec(),
            },
            ModemMsg::TxDone {
                tx_end_us,
                airtime_us,
            } => ModemOwned::TxDone {
                tx_end_us,
                airtime_us,
            },
            ModemMsg::TxRejected { reason } => ModemOwned::TxRejected(reason),
            ModemMsg::Pong {
                token,
                modem_now_us,
            } => ModemOwned::Pong {
                token,
                modem_now_us,
            },
            ModemMsg::Status(s) => ModemOwned::Status(s),
            ModemMsg::Log { level, text } => ModemOwned::Log {
                level,
                text: text.into(),
            },
            ModemMsg::Hello {
                protocol_version,
                fw_version,
                radio_chip,
            } => ModemOwned::Hello {
                protocol_version,
                fw_version,
                radio_chip,
            },
        }
    }
}

/// Splits a byte stream into verified, parsed messages using `parse`.
pub struct StreamDecoder {
    deframer: Deframer,
    scratch: Vec<u8>,
    pub errors: u64,
}

impl Default for StreamDecoder {
    fn default() -> Self {
        Self {
            deframer: Deframer::default(),
            scratch: vec![0u8; modem_proto::MAX_ENCODED],
            errors: 0,
        }
    }
}

impl StreamDecoder {
    /// Feeds bytes and returns every complete `type ‖ payload` block.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for &b in bytes {
            if let Some(block) = self.deframer.push(b) {
                let block = block.to_vec();
                match modem_proto::unframe(&block, &mut self.scratch) {
                    Ok(raw) => out.push(raw.to_vec()),
                    Err(_) => self.errors += 1,
                }
            }
        }
        out
    }
}

/// Reads `f` until EOF or error, sending every parsed host message to `tx`
/// tagged with `tag`. Uses poll so a non-blocking fd works too.
pub fn spawn_host_reader<T: Send + Clone + 'static>(
    mut f: File,
    tag: T,
    tx: Sender<(T, HostOwned)>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut dec = StreamDecoder::default();
        let mut buf = [0u8; 1024];
        loop {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            {
                let mut fds = [PollFd::new(f.as_fd(), PollFlags::POLLIN)];
                match poll(&mut fds, PollTimeout::from(200u16)) {
                    Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
            match f.read(&mut buf) {
                Ok(0) => std::thread::sleep(std::time::Duration::from_millis(5)),
                Ok(n) => {
                    for raw in dec.feed(&buf[..n]) {
                        if let Ok(m) = HostMsg::parse_raw(&raw)
                            && tx.send((tag.clone(), HostOwned::from_msg(&m))).is_err()
                        {
                            return;
                        }
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }
    })
}

/// Host side: reads modem messages from a serial file into `tx` until EOF,
/// an error, `stop`, or `tx`'s receiver is gone. Polls, so `stop` closes a
/// quiet port within 200 ms.
pub fn spawn_modem_reader(
    mut f: File,
    tx: Sender<ModemOwned>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut dec = StreamDecoder::default();
        let mut buf = [0u8; 1024];
        loop {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            {
                let mut fds = [PollFd::new(f.as_fd(), PollFlags::POLLIN)];
                match poll(&mut fds, PollTimeout::from(200u16)) {
                    Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
            match f.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    for raw in dec.feed(&buf[..n]) {
                        if let Ok(m) = ModemMsg::parse_raw(&raw)
                            && tx.send(ModemOwned::from_msg(&m)).is_err()
                        {
                            return;
                        }
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::Interrupted
                        || e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
        }
    })
}
