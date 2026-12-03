/*
 * Memory map for Pro Micro nRF52840 / Nice!Nano with Adafruit nRF52 UF2 Bootloader.
 *
 * Default below preserves pre-flashed SoftDevice S140 (0x0000_1000..0x0002_6000)
 * and top UF2 bootloader / UICR pages (0x000F_4000..0x0010_0000).
 *
 * If your board uses a SoftDevice-less UF2 bootloader, change FLASH to:
 *   FLASH : ORIGIN = 0x00001000, LENGTH = 972K
 *   RAM   : ORIGIN = 0x20000008, LENGTH = 255K
 * Run `cargo clean` after modifying memory.x.
 */
MEMORY
{
    FLASH : ORIGIN = 0x00026000, LENGTH = 824K
    RAM   : ORIGIN = 0x20004000, LENGTH = 240K
}
