use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::ppu::Ppu;
use crate::timer::Timer;

pub struct Bus {
    pub cart: Cartridge,
    pub ppu: Ppu,
    pub apu: Apu,
    timer: Timer,
    wram: [u8; 0x2000],
    hram: [u8; 0x7F],
    pub ie: u8,
    pub iflag: u8,
    pub buttons: u8,
    joyp: u8,
    sb: u8,
    sc: u8,
    serial: u16,
    pub cycles: i32,
}

impl Bus {
    pub fn new(cart: Cartridge, sample_rate: u32) -> Self {
        Bus {
            cart,
            ppu: Ppu::new(),
            apu: Apu::new(sample_rate),
            timer: Timer::new(),
            wram: [0; 0x2000],
            hram: [0; 0x7F],
            ie: 0,
            iflag: 0x01,
            buttons: 0,
            joyp: 0x30,
            sb: 0,
            sc: 0,
            serial: 0,
            cycles: 0,
        }
    }

    pub fn tick(&mut self) {
        self.cycles += 1;
        if self.timer.tick() {
            self.iflag |= 0x04;
        }
        self.iflag |= self.ppu.tick();
        self.apu.tick(self.timer.div);
        if self.serial > 0 {
            self.serial -= 1;
            if self.serial == 0 {
                self.sb = 0xFF;
                self.sc &= 0x7F;
                self.iflag |= 0x08;
            }
        }
    }

    pub fn read(&mut self, addr: u16) -> u8 {
        self.tick();
        self.peek(addr)
    }

    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF | 0xA000..=0xBFFF => self.cart.read(addr),
            0x8000..=0x9FFF | 0xFE00..=0xFE9F | 0xFF40..=0xFF4B => self.ppu.read(addr),
            0xC000..=0xFDFF => self.wram[addr as usize & 0x1FFF],
            0xFF00 => {
                let dirs = if self.joyp & 0x10 == 0 {
                    self.buttons & 0x0F
                } else {
                    0
                };
                let keys = if self.joyp & 0x20 == 0 {
                    self.buttons >> 4
                } else {
                    0
                };
                (0xCF | self.joyp) & !(dirs | keys)
            }
            0xFF01 => self.sb,
            0xFF02 => self.sc | 0x7E,
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => self.iflag | 0xE0,
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF80..=0xFFFE => self.hram[addr as usize & 0x7F],
            0xFFFF => self.ie,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        self.tick();
        match addr {
            0x0000..=0x7FFF | 0xA000..=0xBFFF => self.cart.write(addr, val),
            0xFF46 => {
                for i in 0..0xA0 {
                    let byte = self.peek((val as u16) << 8 | i);
                    self.ppu.write(0xFE00 | i, byte);
                }
                self.ppu.write(addr, val);
            }
            0x8000..=0x9FFF | 0xFE00..=0xFE9F | 0xFF40..=0xFF4B => self.ppu.write(addr, val),
            0xC000..=0xFDFF => self.wram[addr as usize & 0x1FFF] = val,
            0xFF00 => self.joyp = val & 0x30,
            0xFF01 => self.sb = val,
            0xFF02 => {
                self.sc = val;
                if val == 0x81 {
                    self.serial = 1024;
                }
            }
            0xFF04..=0xFF07 => self.timer.write(addr, val),
            0xFF0F => self.iflag = val & 0x1F,
            0xFF10..=0xFF3F => self.apu.write(addr, val),
            0xFF80..=0xFFFE => self.hram[addr as usize & 0x7F] = val,
            0xFFFF => self.ie = val,
            _ => {}
        }
    }
}
