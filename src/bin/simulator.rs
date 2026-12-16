use minifb::{Key, KeyRepeat, Window, WindowOptions};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sticks3_conway::{H, Life, W};

fn main() -> Result<(), minifb::Error> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let mut life = Life::new(seed);
    life.randomize();
    const SIZE: usize = 12;
    let mut frame = vec![0; W * H * SIZE * SIZE];
    let mut window = Window::new(
        "StickS3 Conway",
        W * SIZE,
        H * SIZE,
        WindowOptions::default(),
    )?;
    window.set_target_fps(60);
    let mut next = Instant::now();
    while window.is_open() && !window.is_key_down(Key::Escape) {
        for key in window.get_keys_pressed(KeyRepeat::Yes) {
            if !matches!(key, Key::Left | Key::Right) && !window.is_key_pressed(key, KeyRepeat::No)
            {
                continue;
            }
            match key {
                Key::Space => life.paused = !life.paused,
                Key::Right => {
                    life.paused = true;
                    life.step()
                }
                Key::Left => life.rewind(),
                Key::R => life.randomize(),
                Key::P => life.next_pattern(),
                Key::C => life.next_palette(),
                Key::S => life.next_speed(),
                Key::A => life.auto = !life.auto,
                _ => continue,
            }
            next = Instant::now() + Duration::from_secs_f64(1. / life.fps() as f64);
        }
        let now = Instant::now();
        if now >= next {
            life.tick();
            let delay = Duration::from_secs_f64(1. / life.fps() as f64);
            next += delay;
            if next <= now {
                next = now + delay;
            }
        }
        for (i, color) in life.colors().enumerate() {
            let start = (i / W * SIZE * W + i % W) * SIZE;
            for row in 0..SIZE {
                let offset = start + row * W * SIZE;
                frame[offset..offset + SIZE].fill(color);
            }
        }
        window.set_title(&format!(
            "Conway   ·   {}   ·   {}   ·   Gen {}   ·   {} alive   ·   {}   ·   Auto {}",
            life.pattern(),
            life.palette(),
            life.generation,
            life.population(),
            if life.paused {
                "Paused".into()
            } else {
                format!("{} gen/s", life.fps())
            },
            if life.auto { "on" } else { "off" }
        ));
        window.update_with_buffer(&frame, W * SIZE, H * SIZE)?;
    }
    Ok(())
}
