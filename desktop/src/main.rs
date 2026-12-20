use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, OutputCallbackInfo, StreamConfig};
use gb_core::{GameBoy, HEIGHT, WIDTH};
use minifb::{Key, Scale, ScaleMode, Window, WindowOptions};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SAMPLE_RATE: u32 = 48000;
const QUEUE_LIMIT: usize = SAMPLE_RATE as usize * 2 * 60 / 1000;
const KEYS: [(Key, u8); 8] = [
    (Key::Right, gb_core::RIGHT),
    (Key::Left, gb_core::LEFT),
    (Key::Up, gb_core::UP),
    (Key::Down, gb_core::DOWN),
    (Key::X, gb_core::A),
    (Key::Z, gb_core::B),
    (Key::Backspace, gb_core::SELECT),
    (Key::Enter, gb_core::START),
];

fn main() {
    let rom_path = std::env::args()
        .nth(1)
        .expect("kullanım: gb-desktop <oyun.gb>");
    let sav_path = PathBuf::from(&rom_path).with_extension("sav");
    let rom = std::fs::read(&rom_path).expect("ROM okunamadı");
    let save = std::fs::read(&sav_path).unwrap_or_default();
    let mut gb = GameBoy::new(rom, &save, SAMPLE_RATE).expect("ROM açılamadı");

    let queue = Arc::new(Mutex::new(VecDeque::<i16>::new()));
    let source = queue.clone();
    // Varsayılan tampon bazı Linux kurulumlarında bir saniyeyi aşar ve oyun takılır.
    let config = StreamConfig {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        buffer_size: BufferSize::Fixed(1024),
    };
    let stream = cpal::default_host()
        .default_output_device()
        .expect("ses aygıtı bulunamadı")
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &OutputCallbackInfo| {
                let mut queue = source.lock().expect("ses kuyruğu kilitlenemedi");
                for sample in out {
                    *sample = queue.pop_front().unwrap_or(0) as f32 / 32768.0;
                }
            },
            |_| {},
            None,
        )
        .expect("ses akışı açılamadı");
    stream.play().expect("ses başlatılamadı");

    let options = WindowOptions {
        resize: true,
        scale: Scale::X4,
        scale_mode: ScaleMode::AspectRatioStretch,
        ..WindowOptions::default()
    };
    let mut window = Window::new("Game Boy", WIDTH, HEIGHT, options).expect("pencere açılamadı");
    window.set_target_fps(0);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let buttons = KEYS
            .iter()
            .filter(|(key, _)| window.is_key_down(*key))
            .fold(0, |mask, (_, button)| mask | button);
        gb.run_frame(buttons);
        queue
            .lock()
            .expect("ses kuyruğu kilitlenemedi")
            .extend(gb.take_audio());
        window
            .update_with_buffer(gb.frame(), WIDTH, HEIGHT)
            .expect("pencere güncellenemedi");
        // Ses aygıtı durursa pencere donmasın diye bekleme en çok 20 ms sürer.
        let start = Instant::now();
        while queue.lock().expect("ses kuyruğu kilitlenemedi").len() > QUEUE_LIMIT
            && start.elapsed() < Duration::from_millis(20)
        {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    let save = gb.save_data();
    if !save.is_empty() {
        std::fs::write(&sav_path, save).expect("kayıt yazılamadı");
    }
}
