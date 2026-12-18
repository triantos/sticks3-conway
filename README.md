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

Release after at least 550 ms for a hold. Arrow keys pause the simulator.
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
Firmware updates currently require USB. Motion controls and persistent settings
are future work.

## License

[MIT](LICENSE)
