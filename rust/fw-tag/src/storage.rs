//! Internal-flash storage for `seq_reserved`, the provisioned config and the
//! retained state (spec 6.5, 10.1, 10.6), using `sequential-storage` for wear
//! levelling.
//!
//! Region: the last 32 KiB of flash, 0xF8000–0x100000, excluded from the
//! application in `memory.x` (ADR 0033).

use beacon_core::state::Retained;
use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_nrf::nvmc::Nvmc;
use fw_board::config::{self, Provisioned, RECORD_LEN};
use sequential_storage::cache::{Cache, Uncached};
use sequential_storage::map::{MapConfig, MapStorage};

pub const STORAGE_START: u32 = 0x000F_8000;
pub const STORAGE_END: u32 = 0x0010_0000;

const KEY_CONFIG: u8 = 1;
const KEY_SEQ_RESERVED: u8 = 2;
const KEY_RETAINED: u8 = 3;

type Flash = BlockingAsync<Nvmc<'static>>;
type NoCache = Cache<Uncached, Uncached, Uncached, u8>;

#[derive(Debug, defmt::Format)]
pub enum StorageError {
    Config,
    Flash,
    Corrupt,
}

pub struct Storage {
    map: MapStorage<u8, Flash, NoCache>,
    buf: [u8; 128],
}

impl Storage {
    pub fn new(nvmc: Nvmc<'static>) -> Result<Self, StorageError> {
        let cfg = MapConfig::<Flash>::try_new(STORAGE_START..STORAGE_END)
            .map_err(|_| StorageError::Config)?;
        Ok(Self {
            map: MapStorage::new(BlockingAsync::new(nvmc), cfg, NoCache::new_uncached()),
            buf: [0; 128],
        })
    }

    async fn fetch(&mut self, key: u8, out: &mut [u8]) -> Result<Option<usize>, StorageError> {
        let item: Option<&[u8]> = self
            .map
            .fetch_item(&mut self.buf, &key)
            .await
            .map_err(|_| StorageError::Flash)?;
        Ok(item.and_then(|bytes| {
            let n = bytes.len().min(out.len());
            out.get_mut(..n)?.copy_from_slice(bytes.get(..n)?);
            Some(n)
        }))
    }

    async fn store(&mut self, key: u8, value: &[u8]) -> Result<(), StorageError> {
        self.map
            .store_item(&mut self.buf, &key, &value)
            .await
            .map_err(|_| StorageError::Flash)
    }

    /// The provisioned config, or the default (unprovisioned) one.
    pub async fn load_config(&mut self) -> Result<Provisioned, StorageError> {
        let mut b = [0u8; RECORD_LEN];
        match self.fetch(KEY_CONFIG, &mut b).await? {
            None => Ok(Provisioned::default()),
            Some(_) => Provisioned::decode(&b).map_err(|_| StorageError::Corrupt),
        }
    }

    pub async fn save_config(&mut self, cfg: &Provisioned) -> Result<(), StorageError> {
        let rec = cfg.encode();
        self.store(KEY_CONFIG, &rec).await
    }

    /// Persisted `seq_reserved`; 0 on a fresh tag.
    pub async fn load_seq_reserved(&mut self) -> Result<u32, StorageError> {
        let mut b = [0u8; 6];
        match self.fetch(KEY_SEQ_RESERVED, &mut b).await? {
            None => Ok(0),
            Some(_) => config::decode_seq_reserved(&b).ok_or(StorageError::Corrupt),
        }
    }

    pub async fn save_seq_reserved(&mut self, v: u32) -> Result<(), StorageError> {
        let b = config::encode_seq_reserved(v);
        self.store(KEY_SEQ_RESERVED, &b).await
    }

    /// The retained state (spec 10.6). Missing or corrupt reads as IDLE: it can
    /// only resume an emergency, never block a boot.
    pub async fn load_retained(&mut self) -> Retained {
        let mut b = [0u8; 5];
        match self.fetch(KEY_RETAINED, &mut b).await {
            Ok(Some(_)) => config::decode_retained(&b).unwrap_or_else(|| {
                defmt::error!("retained state corrupt: starting IDLE");
                Retained::default()
            }),
            Ok(None) => Retained::default(),
            Err(e) => {
                defmt::error!("retained state unreadable: {}", e);
                Retained::default()
            }
        }
    }

    pub async fn save_retained(&mut self, r: Retained) -> Result<(), StorageError> {
        let b = config::encode_retained(r);
        self.store(KEY_RETAINED, &b).await
    }
}
