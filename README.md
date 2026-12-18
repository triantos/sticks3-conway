# StickS3 Conway

Conway’s Game of Life for the M5Stack StickS3 and a native desktop simulator.
Both use the same Rust engine and palettes. The 40 × 22 grid wraps at every
edge and starts at 20 generations per second. Each cell occupies 6 × 6 LCD
pixels. The 240 × 135 display has one black row above the grid and two below.
The simulator shows the same frame at 4× scale.
Trails fade over six generations and never count as live neighbors.

## Run on a Mac

Install stable Rust via rustup and the Xcode command line tools. Run
`make simulator` to open the window or `make check` for formatting, tests
and Clippy. Desktop builds don't require the ESP toolchain.

| Action | Mac | StickS3 |
| --- | --- | --- |
| Pause or resume | Space | Tap KEY1 |
| Cycle colors | C | Hold KEY1 |
| Cycle speed (1, 5, 10, 20, 30) | S | Tap KEY2 while running |
| Next seed | P | Hold KEY2 while running |
| Step forward | Right | Tap KEY2 while paused |
| Rewind | Left | Hold KEY2 while paused |
| Fresh random world | R | Cycle seeds to Random |
| Toggle automatic reseeding | A | Always enabled |
| Quit | Esc | |

KEY1 changes the palette once at 550 ms, while still held. Releasing it
afterward leaves the pause state unchanged. KEY2 acts on release, with the
same 550 ms threshold. Arrow keys pause the simulator.
Rewind restores up to 24 generations including colors. A new seed clears
history. Try Glider, Acorn, R-pentomino, Diehard and Pulsar. A repeating
world with period 1–8 is replaced after about five seconds of repetition
at a steady speed. Pause to keep a pattern on screen.

## Build for StickS3

Install espup and espflash from the esp-rs releases or Cargo. Run
`espup install --targets esp32s3` once. Then run `make firmware`.
The Makefile loads ~/export-esp.sh for the build. It produces
`target/xtensa-esp32s3-none-elf/release/firmware` without writing to USB.

The first build targets the [StickS3 K150](https://docs.m5stack.com/en/core/StickS3).
LCD setup follows the M5GFX [board specification](https://github.com/m5stack/M5GFX/blob/master/extras/board_spec/boards/m5sticks3.json)
and [M5PM1 power sequence](https://github.com/m5stack/M5GFX/blob/master/src/board_detect/m5/pmic_ops.hpp).
Motion controls and persistent settings are future work.

## Wi-Fi updates

### First installation over USB

The earlier single-application layout cannot receive wireless updates.
Install the Wi-Fi build once via USB using the included 8 MB partition table.
This **replaces the bootloader, partition table and factory application and
clears OTA boot selection**. Back up anything you need before changing layouts.
Check the serial port with `espflash list-ports` and substitute it below.

```sh
make firmware
espflash flash --chip esp32s3 --flash-size 8mb --port /dev/cu.usbmodem1101 \
  --before usb-reset --after watchdog-reset --partition-table partitions.csv \
  --target-app-partition factory --erase-parts otadata \
  target/xtensa-esp32s3-none-elf/release/firmware
```

### Subsequent updates

1. On the Mac run `make ota-image` **before leaving your normal network**.
   This builds and validates the application with espflash and Python 3.
2. Hold KEY1 and KEY2 through the startup color bars while tapping power
   once to reset. Release both when prompted. Normal startup leaves Wi-Fi off.
3. Join **StickS3-Conway** using the temporary password on the screen.
   Stay connected even though the network has no Internet. If the Mac saved
   an earlier password, forget that network and join again.
4. Run `make upload` from the same directory. This sends the already-built
   image to 192.168.4.1 on TCP port 4242. Keep the device powered.
5. Compare all 16 hexadecimal characters on the Mac and the StickS3.
   Press KEY1 only if they match. KEY2 cancels. The device restarts after
   installation, cancellation, a failed transfer or a five-minute timeout.
   Rejoin your usual Wi-Fi.

The updater writes the inactive OTA slot, reads it back and checks the
appended SHA-256 digest before offering activation. The displayed fingerprint
is the first eight bytes of that digest. Only install a build you trust.
This workflow does not verify publisher signatures. The default bootloader
does not automatically roll back a crashing image. Use the USB installation
above for recovery. Keep the same partition layout for wireless updates.

## License

[MIT](LICENSE)
