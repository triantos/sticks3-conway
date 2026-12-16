#![no_std]
#![no_main]
use esp_hal::{
    Blocking,
    gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull},
    i2c::master::{self as i2c, I2c},
    spi::master::{self as spi, Spi},
    time::{Instant, Rate},
};
use static_cell::StaticCell;
use sticks3_conway::{H, Life, W};
esp_bootloader_esp_idf::esp_app_desc!();
static WORLD: StaticCell<Life> = StaticCell::new();

// Enable the LCD rail through GPIO2 on the StickS3's M5PM1.
// Preserve the other power outputs. See M5GFX board_detect/m5/pmic_ops.hpp.
fn power_display(bus: &mut I2c<'_, Blocking>) -> Result<(), i2c::Error> {
    const PM: u8 = 0x6e;
    bus.write(PM, &[9, 0])?;
    for (reg, clear, set) in [(0x16, 0x30, 0), (0x10, 0, 4), (0x13, 4, 0), (0x11, 0, 4)] {
        let mut val = [0];
        bus.write_read(PM, &[reg], &mut val)?;
        bus.write(PM, &[reg, (val[0] & !clear) | set])?;
    }
    Ok(())
}

struct Display<'a> {
    spi: Spi<'a, Blocking>,
    dc: Output<'a>,
}
impl Display<'_> {
    fn command(&mut self, cmd: u8, data: &[u8]) {
        self.dc.set_low();
        self.spi.write(&[cmd]).unwrap();
        self.dc.set_high();
        if !data.is_empty() {
            self.spi.write(data).unwrap()
        }
    }
    fn init(&mut self) {
        self.command(0x11, &[]); // Sleep out
        delay_ms(120);
        self.command(0x3a, &[0x55]); // RGB565
        self.command(0x36, &[0x60]); // landscape
        self.command(0x21, &[]); // inversion on
        self.command(0x2a, &[0, 40, 1, 23]); // X = 40..279
        self.command(0x2b, &[0, 52, 0, 186]); // Y = 52..186
        self.command(0x29, &[]);
    }
    fn draw(&mut self, life: &Life) {
        self.command(0x2c, &[]);
        let mut line = [0; W * 3 * 2];
        let mut colors = life.colors();
        for _ in 0..H {
            for cell in line.chunks_exact_mut(6) {
                let c = colors.next().unwrap();
                let rgb = (((c >> 8) & 0xf800) | ((c >> 5) & 0x7e0) | ((c >> 3) & 31)) as u16;
                for pixel in cell.chunks_exact_mut(2) {
                    pixel.copy_from_slice(&rgb.to_be_bytes());
                }
            }
            for _ in 0..3 {
                self.spi.write(&line).unwrap();
            }
        }
    }
}

// Debounce on release. Report false for a tap, true for a hold.
#[derive(Default)]
struct Button {
    down: Option<u64>,
    released: Option<u64>,
}
impl Button {
    fn poll(&mut self, low: bool, now: u64) -> Option<bool> {
        if low {
            self.down.get_or_insert(now);
            self.released = None;
        } else if let Some(start) = self.down {
            let end = *self.released.get_or_insert(now);
            if now - end >= 25 {
                self.down = None;
                if end - start >= 25 {
                    return Some(end - start >= 550);
                }
            }
        }
        None
    }
}

#[esp_hal::main]
fn main() -> ! {
    let p =
        esp_hal::init(esp_hal::Config::default().with_cpu_clock(esp_hal::clock::CpuClock::max()));
    let mut i2c = I2c::new(p.I2C0, i2c::Config::default())
        .unwrap()
        .with_sda(p.GPIO47)
        .with_scl(p.GPIO48);
    while power_display(&mut i2c).is_err() {
        delay_ms(100);
    }
    let output = OutputConfig::default();
    let mut light = Output::new(p.GPIO38, Level::Low, output);
    let mut reset = Output::new(p.GPIO21, Level::Low, output);
    let _cs = Output::new(p.GPIO41, Level::Low, output);
    let mut screen = Display {
        dc: Output::new(p.GPIO45, Level::High, output),
        spi: Spi::new(
            p.SPI2,
            spi::Config::default().with_frequency(Rate::from_mhz(40)),
        )
        .unwrap()
        .with_sck(p.GPIO40)
        .with_mosi(p.GPIO39),
    };
    delay_ms(20);
    reset.set_high();
    delay_ms(120);
    screen.init();
    let pull = InputConfig::default().with_pull(Pull::Up);
    let key1 = Input::new(p.GPIO11, pull);
    let key2 = Input::new(p.GPIO12, pull);
    let mut a = Button::default();
    let mut b = Button::default();
    let start = Instant::now();
    let life = WORLD.init_with(|| Life::new(start.duration_since_epoch().as_micros() as u32));
    life.randomize();
    screen.draw(life);
    light.set_high();
    let mut next = 50;
    loop {
        let now = start.elapsed().as_millis();
        let mut dirty = false;
        if let Some(hold) = a.poll(key1.is_low(), now) {
            if hold {
                life.next_palette()
            } else {
                life.paused = !life.paused
            }
            dirty = true;
        }
        if let Some(hold) = b.poll(key2.is_low(), now) {
            match (life.paused, hold) {
                (true, true) => life.rewind(),
                (true, false) => life.step(),
                (false, true) => life.next_pattern(),
                (false, false) => life.next_speed(),
            }
            dirty = true;
        }
        if dirty || now >= next {
            if !dirty && !life.paused {
                life.tick();
                dirty = true;
            }
            next = now + 1000 / u64::from(life.fps());
        }
        if dirty {
            screen.draw(life);
        }
        delay_ms(3);
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

fn delay_ms(ms: u64) {
    let start = Instant::now();
    while start.elapsed().as_millis() < ms {
        core::hint::spin_loop()
    }
}
