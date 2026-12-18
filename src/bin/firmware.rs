#![no_std]
#![no_main]
#[path = "firmware/update.rs"]
mod update;
use esp_hal::{
    Blocking,
    gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull},
    i2c::master::{self as i2c, I2c},
    spi::master::{self as spi, Spi},
    time::{Instant, Rate},
};
use esp_println::println;
use static_cell::StaticCell;
use sticks3_conway::{HEIGHT, Life, WIDTH};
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
    cs: Output<'a>,
    dc: Output<'a>,
}
impl Display<'_> {
    fn command(&mut self, cmd: u8, data: &[u8]) {
        self.cs.set_low();
        self.dc.set_low();
        self.spi.write(&[cmd]).unwrap();
        self.dc.set_high();
        if !data.is_empty() {
            self.spi.write(data).unwrap()
        }
        self.cs.set_high();
    }
    fn init(&mut self) {
        self.command(0x01, &[]); // Software reset
        delay_ms(150);
        // ST7789 panel settings from M5GFX Panel_ST7789.hpp.
        self.command(0xb7, &[0x35]); // Gate control
        self.command(0xbb, &[0x28]); // VCOM
        self.command(0xc0, &[0x0c]); // LCM control
        self.command(0xc2, &[1, 0xff]);
        self.command(0xc3, &[0x10]);
        self.command(0xc4, &[0x20]);
        self.command(0xd0, &[0xa4, 0xa1]); // Power control
        self.command(0xb0, &[0, 0xc0]); // RAM control
        self.command(0x11, &[]); // Sleep out
        delay_ms(130);
        self.command(0x38, &[]); // Idle off
        self.command(0x13, &[]); // Normal mode
        self.command(0x3a, &[0x55]); // RGB565
        self.command(0x36, &[0x60]); // landscape
        self.command(0x21, &[]); // inversion on
        self.command(0x29, &[]);
        delay_ms(100);
    }
    fn begin_frame(&mut self) {
        self.command(0x2a, &[0, 40, 1, 23]); // X = 40..279
        self.command(0x2b, &[0, 52, 0, 186]); // Y = 52..186
        self.cs.set_low();
        self.dc.set_low();
        self.spi.write(&[0x2c]).unwrap();
        self.dc.set_high();
    }
    fn test_pattern(&mut self) {
        self.begin_frame();
        let mut line = [0; WIDTH * 2];
        for (bar, color) in line
            .as_chunks_mut::<120>()
            .0
            .iter_mut()
            .zip([0xf800u16, 0x07e0, 0x001f, 0xffff])
        {
            for pixel in bar.as_chunks_mut::<2>().0 {
                pixel.copy_from_slice(&color.to_be_bytes());
            }
        }
        for _ in 0..HEIGHT {
            self.spi.write(&line).unwrap();
        }
        self.cs.set_high();
    }
    fn draw(&mut self, life: &Life) {
        self.begin_frame();
        let mut line = [0; WIDTH * 2];
        life.render(|row, copies| {
            for (pixel, &c) in line.as_chunks_mut::<2>().0.iter_mut().zip(row) {
                let rgb = (((c >> 8) & 0xf800) | ((c >> 5) & 0x7e0) | ((c >> 3) & 31)) as u16;
                pixel.copy_from_slice(&rgb.to_be_bytes());
            }
            for _ in 0..copies {
                self.spi.write(&line).unwrap();
            }
        });
        self.cs.set_high();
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
    println!("StickS3 Conway boot");
    delay_ms(200);
    while let Err(e) = power_display(&mut i2c) {
        println!("LCD power error {e:?}");
        delay_ms(500);
    }
    let output = OutputConfig::default();
    let mut light = Output::new(p.GPIO38, Level::Low, output);
    let mut reset = Output::new(p.GPIO21, Level::Low, output);

    let mut screen = Display {
        cs: Output::new(p.GPIO41, Level::High, output),
        dc: Output::new(p.GPIO45, Level::High, output),
        spi: Spi::new(
            p.SPI3,
            spi::Config::default().with_frequency(Rate::from_mhz(20)),
        )
        .unwrap()
        .with_sck(p.GPIO40)
        .with_mosi(p.GPIO39),
    };
    delay_ms(20);
    reset.set_high();
    delay_ms(120);
    screen.init();
    screen.test_pattern();
    light.set_high();
    println!("LCD test pattern sent");
    delay_ms(1800);
    let pull = InputConfig::default().with_pull(Pull::Up);
    let key1 = Input::new(p.GPIO11, pull);
    let key2 = Input::new(p.GPIO12, pull);
    // Sample only at boot, so gameplay cannot accidentally turn on Wi-Fi.
    if key1.is_low() && key2.is_low() {
        screen.message(["WI-FI UPDATE", "Release both keys", "", "", "", ""]);
        while key1.is_low() || key2.is_low() {
            delay_ms(20);
        }
        let source = esp_hal::rng::TrngSource::new(p.RNG, p.ADC1);
        let mut entropy = [0; 20];
        esp_hal::rng::Trng::try_new().unwrap().read(&mut entropy);
        drop(source);
        esp_alloc::heap_allocator!(size: 96 * 1024);
        let timer = esp_hal::timer::timg::TimerGroup::new(p.TIMG0);
        esp_rtos::start(timer.timer0);
        static EXEC: StaticCell<esp_rtos::embassy::Executor> = StaticCell::new();
        EXEC.init(esp_rtos::embassy::Executor::new())
            .run(|spawner| {
                spawner.spawn(
                    update::run(spawner, screen, key1, key2, p.WIFI, p.FLASH, entropy).unwrap(),
                );
            });
    }
    let mut a = Button::default();
    let mut b = Button::default();
    let start = Instant::now();
    let life = WORLD.init_with(|| Life::new(start.duration_since_epoch().as_micros() as u32));
    life.randomize();
    screen.draw(life);
    let mut report = 0;
    let mut next = 50;
    loop {
        let now = start.elapsed().as_millis();
        if now >= report {
            println!(
                "Life gen={} alive={} paused={}",
                life.generation,
                life.population(),
                life.paused
            );
            report = now + 2000;
        }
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
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("Panic {info}");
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
