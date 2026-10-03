/* nRF52840 (RAK4631), no SoftDevice. The factory UF2 bootloader is
   overwritten when flashing over SWD (docs/procedures/01-flashing.md). */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 1024K
  RAM   : ORIGIN = 0x20000000, LENGTH = 256K
}
