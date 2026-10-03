/* nRF52840 (RAK4631), no SoftDevice. The factory UF2 bootloader is
   overwritten when flashing over SWD (docs/procedures/01-flashing.md).
   The last 32 KiB (0xF8000-0x100000) hold seq_reserved and the provisioned
   config (src/storage.rs, ADR 0033) and are excluded from FLASH. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 992K
  RAM   : ORIGIN = 0x20000000, LENGTH = 256K
}
