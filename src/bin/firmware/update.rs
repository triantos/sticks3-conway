//! Boot-only, single-session access point. Reboot to return to Life.
use super::Display;
use core::{
    fmt::Write,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
};
use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_net::{Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4, tcp::TcpSocket};
use embassy_time::{Duration, Timer, with_timeout};
use embedded_graphics::{
    framebuffer::Framebuffer,
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::{Rgb565, raw::BigEndian},
    prelude::*,
    text::{Alignment, Text},
};
use esp_bootloader_esp_idf::{ota_updater::OtaUpdater, partitions::PARTITION_TABLE_MAX_LEN};
use esp_hal::{
    flash::{Config as FlashConfig, Flash},
    gpio::Input,
    peripherals::{FLASH, WIFI},
    system::software_reset,
};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config, ControllerConfig, Interface, WifiController,
    ap::AccessPointConfig,
};
use heapless::String;
use sha2::{Digest, Sha256};
use static_cell::StaticCell;

const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);
const SECTOR: usize = 4096;

impl Display<'_> {
    pub(super) fn message(&mut self, lines: [&str; 6]) {
        self.begin_frame();
        for (index, line) in lines.iter().enumerate() {
            let mut band = Framebuffer::<Rgb565, _, BigEndian, 240, 22, { 240 * 22 * 2 }>::new();
            let color = if index == 0 {
                Rgb565::CYAN
            } else {
                Rgb565::WHITE
            };
            Text::with_alignment(
                line,
                Point::new(120, 17),
                MonoTextStyle::new(&FONT_10X20, color),
                Alignment::Center,
            )
            .draw(&mut band)
            .unwrap();
            self.spi.write(band.data()).unwrap();
        }
        self.spi.write(&[0; 240 * 3 * 2]).unwrap();
        self.cs.set_high();
    }
}

#[embassy_executor::task]
async fn network(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

#[embassy_executor::task]
async fn dhcp(stack: Stack<'static>) {
    use edge_dhcp::{
        io,
        server::{Server, ServerOptions},
    };
    use edge_nal::UdpBind;
    use edge_nal_embassy::{Udp, UdpBuffers};
    let buffers = UdpBuffers::<1, 1500, 1500, 3>::new();
    let udp = Udp::new(stack, &buffers);
    let mut socket = udp
        .bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 67)))
        .await
        .unwrap();
    let mut buf = [0; 1500];
    let mut server = Server::<_, 4>::new_with_et(IP);
    loop {
        let _ = io::server::run(
            &mut server,
            &ServerOptions::new(IP, None),
            &mut socket,
            &mut buf,
        )
        .await;
        Timer::after_millis(250).await;
    }
}

#[embassy_executor::task]
pub async fn run(
    spawner: Spawner,
    mut screen: Display<'static>,
    yes: Input<'static>,
    cancel: Input<'static>,
    wifi: WIFI<'static>,
    flash: FLASH<'static>,
    entropy: [u8; 20],
) {
    let mut password = String::<12>::new();
    for b in &entropy[..12] {
        password
            .push(b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"[(b & 31) as usize] as char)
            .unwrap();
    }
    let seed = u64::from_le_bytes(entropy[12..].try_into().unwrap());
    let ap = AccessPointConfig::default()
        .with_ssid("StickS3-Conway".try_into().unwrap())
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            password.as_str().try_into().unwrap(),
        ));
    let device = Interface::access_point();
    let Ok(_controller) = WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(Config::AccessPoint(ap)),
    ) else {
        screen.message(["WI-FI ERROR", "Restarting", "", "", "", ""]);
        Timer::after_secs(3).await;
        software_reset()
    };
    static RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();
    let config = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: Ipv4Cidr::new(IP, 24),
        gateway: None,
        dns_servers: Default::default(),
    });
    let (stack, runner) =
        embassy_net::new(device, config, RESOURCES.init(StackResources::new()), seed);
    spawner.spawn(network(runner).unwrap());
    spawner.spawn(dhcp(stack).unwrap());
    screen.message([
        "WI-FI UPDATE",
        "Join StickS3-Conway",
        &password,
        "Run make upload",
        "5 minute limit",
        "KEY2 cancels",
    ]);
    let status = session(stack, flash, &mut screen, &yes, &cancel)
        .await
        .unwrap_or_else(|e| e);
    screen.message(["WI-FI UPDATE", "", status, "Restarting...", "", ""]);
    Timer::after_secs(2).await;
    software_reset()
}

async fn pressed(key: &Input<'_>) {
    loop {
        if key.is_low() {
            Timer::after_millis(50).await;
            if key.is_low() {
                return;
            }
        }
        Timer::after_millis(25).await;
    }
}

type Result<T> = core::result::Result<T, &'static str>;

async fn read(socket: &mut TcpSocket<'_>, mut bytes: &mut [u8]) -> Result<()> {
    while !bytes.is_empty() {
        let n = socket.read(bytes).await.map_err(|_| "Transfer failed")?;
        if n == 0 {
            return Err("Incomplete transfer");
        }
        bytes = &mut bytes[n..];
    }
    Ok(())
}

async fn session(
    stack: Stack<'static>,
    flash: FLASH<'static>,
    screen: &mut Display<'_>,
    yes: &Input<'_>,
    cancel: &Input<'_>,
) -> Result<&'static str> {
    let mut flash = Flash::new(flash, FlashConfig::default()).map_err(|_| "Flash unavailable")?;
    let mut table = [0; PARTITION_TABLE_MAX_LEN];
    let mut ota = OtaUpdater::new(&mut flash, &mut table).map_err(|_| "USB setup required")?;

    let mut rx = [0; 8192];
    let mut tx = [0; 256];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    // Once the user approves, finish committing the boot choice even if the
    // five-minute window expires or the other button is pressed.
    match with_timeout(
        Duration::from_secs(300),
        select(
            transfer(&mut socket, &mut ota, screen, yes),
            pressed(cancel),
        ),
    )
    .await
    {
        Ok(Either::First(outcome)) => outcome?,
        Ok(Either::Second(())) => return Err("Cancelled"),
        Err(_) => return Err("Timed out"),
    }
    ota.activate_next_partition()
        .map_err(|_| "Activation failed")?;
    let _ = with_timeout(Duration::from_secs(2), async {
        if let Ok(1) = socket.write(b"OK").await {
            let _ = socket.write(b"K").await;
        }
        socket.close();
        let _ = socket.flush().await;
    })
    .await;
    Ok("Update installed")
}

async fn transfer(
    socket: &mut TcpSocket<'_>,
    ota: &mut OtaUpdater<'_, '_>,
    screen: &mut Display<'_>,
    yes: &Input<'_>,
) -> Result<()> {
    let (mut slot, _) = ota.next_partition().map_err(|_| "No update slot")?;
    socket.accept(4242).await.map_err(|_| "Connection failed")?;
    socket.set_timeout(Some(Duration::from_secs(20)));
    let mut header = [0; 8];
    read(socket, &mut header).await?;
    let size = u32::from_be_bytes(header[4..].try_into().unwrap()) as usize;
    if &header[..4] != b"S3C1"
        || size < SECTOR
        || size > slot.capacity()
        || !size.is_multiple_of(16)
    {
        return Err("Invalid size");
    }
    let mut buf = [0xff; SECTOR];
    for offset in (0..size).step_by(SECTOR) {
        let n = (size - offset).min(SECTOR);
        buf.fill(0xff);
        read(socket, &mut buf[..n]).await?;
        if offset == 0
            && !(buf[0] == 0xe9
                && buf[12..14] == [9, 0]
                && buf[23] == 1
                && buf[32..36] == [0x32, 0x54, 0xcd, 0xab]
                && &buf[80..95] == b"sticks3-conway\0")
        {
            return Err("Wrong firmware");
        }
        if offset % (SECTOR * 16) == 0 {
            let mut progress = String::<24>::new();
            write!(progress, "Receiving {}%", offset * 100 / size).unwrap();
            screen.message([
                "WI-FI UPDATE",
                "",
                &progress,
                "",
                "Keep power on",
                "KEY2 cancels",
            ]);
        }
        slot.erase(offset as u32, (offset + SECTOR) as u32)
            .map_err(|_| "Erase failed")?;
        slot.write(offset as u32, &buf)
            .map_err(|_| "Write failed")?;
        Timer::after_millis(1).await;
    }
    screen.message(["WI-FI UPDATE", "", "Verifying flash", "", "", ""]);
    let mut hash = Sha256::new();
    let end = size - 32;
    for offset in (0..end).step_by(SECTOR) {
        let n = (end - offset).min(SECTOR);
        slot.read(offset as u32, &mut buf[..n])
            .map_err(|_| "Read failed")?;
        hash.update(&buf[..n]);
        Timer::after_millis(1).await;
    }
    let digest = hash.finalize();
    let mut stored = [0; 32];
    slot.read(end as u32, &mut stored)
        .map_err(|_| "Read failed")?;
    if digest[..] != stored {
        return Err("Bad checksum");
    }
    socket.set_timeout(None);
    let mut fingerprint = String::<16>::new();
    for byte in &stored[..8] {
        write!(fingerprint, "{byte:02X}").unwrap();
    }
    screen.message([
        "CHECK MAC HASH",
        &fingerprint,
        "",
        "Match before install",
        "KEY1 installs",
        "KEY2 cancels",
    ]);
    while yes.is_low() {
        Timer::after_millis(25).await;
    }
    pressed(yes).await;
    Ok(())
}
