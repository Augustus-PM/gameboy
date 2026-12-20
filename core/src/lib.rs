mod apu;
mod bus;
mod cartridge;
mod cpu;
mod ppu;
mod timer;

use bus::Bus;
use cartridge::Cartridge;
use cpu::Cpu;

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;

// run_frame'e verilen tuş maskesi
pub const RIGHT: u8 = 0x01;
pub const LEFT: u8 = 0x02;
pub const UP: u8 = 0x04;
pub const DOWN: u8 = 0x08;
pub const A: u8 = 0x10;
pub const B: u8 = 0x20;
pub const SELECT: u8 = 0x40;
pub const START: u8 = 0x80;

pub struct GameBoy {
    cpu: Cpu,
    bus: Bus,
}

impl GameBoy {
    /// `save`: önceki `save_data` çıktısı, yoksa boş dilim.
    pub fn new(rom: Vec<u8>, save: &[u8], sample_rate: u32) -> Result<Self, &'static str> {
        Ok(GameBoy {
            cpu: Cpu::new(),
            bus: Bus::new(Cartridge::new(rom, save)?, sample_rate),
        })
    }

    /// Bir kare süresi (70 224 T-cycle) çalıştırır.
    pub fn run_frame(&mut self, buttons: u8) {
        if buttons & !self.bus.buttons != 0 {
            self.bus.iflag |= 0x10;
        }
        self.bus.buttons = buttons;
        self.bus.cycles -= 70224 / 4;
        while self.bus.cycles < 0 {
            self.cpu.step(&mut self.bus);
        }
    }

    /// Son tamamlanan kare: 160×144, 0xFFRRGGBB.
    pub fn frame(&self) -> &[u32] {
        &self.bus.ppu.front
    }

    /// Son çağrıdan beri üretilen ses: sol, sağ, sol, sağ…
    pub fn take_audio(&mut self) -> Vec<i16> {
        std::mem::take(&mut self.bus.apu.samples)
    }

    /// Pilli kartuşun kaydı; pil yoksa boş.
    pub fn save_data(&self) -> Vec<u8> {
        self.bus.cart.save_data()
    }

    /// Testler için: saati ilerletmeden bellek okur.
    pub fn peek(&self, addr: u16) -> u8 {
        self.bus.peek(addr)
    }

    /// Testler için: B, C, D, E, H, L.
    pub fn registers(&self) -> &[u8] {
        &self.cpu.r
    }
}
