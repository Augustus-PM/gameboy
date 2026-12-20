use std::time::{SystemTime, UNIX_EPOCH};

pub struct Cartridge {
    rom: Vec<u8>,
    ram: Vec<u8>,
    mbc: u8,
    battery: bool,
    ram_on: bool,
    bank: usize,
    upper: usize,
    mode: bool,
    rtc: [u8; 8],
    rtc_base: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Cartridge {
    pub fn new(rom: Vec<u8>, save: &[u8]) -> Result<Self, &'static str> {
        if rom.len() < 0x8000 {
            return Err("ROM 32 KB'tan kısa");
        }
        let kind = rom[0x147];
        let mbc = match kind {
            0x00 | 0x08 | 0x09 => 0,
            0x01..=0x03 => 1,
            0x05 | 0x06 => 2,
            0x0F..=0x13 => 3,
            0x19..=0x1E => 5,
            _ => return Err("desteklenmeyen kartuş türü"),
        };
        let ram_len = match rom[0x149] {
            _ if mbc == 2 => 512,
            1 => 0x800,
            2 => 0x2000,
            3 => 0x8000,
            4 => 0x20000,
            5 => 0x10000,
            _ => 0,
        };
        let mut ram = vec![0; ram_len];
        let n = ram_len.min(save.len());
        ram[..n].copy_from_slice(&save[..n]);
        let rtc_base = match save.get(ram_len..ram_len + 8) {
            Some(b) => b.iter().rev().fold(0, |t, &x| t << 8 | x as u64),
            None => now(),
        };
        Ok(Cartridge {
            rom,
            ram,
            mbc,
            battery: matches!(kind, 0x03 | 0x06 | 0x09 | 0x0F | 0x10 | 0x13 | 0x1B | 0x1E),
            ram_on: mbc == 0,
            bank: 1,
            upper: 0,
            mode: false,
            rtc: [0; 8],
            rtc_base,
        })
    }

    pub fn save_data(&self) -> Vec<u8> {
        if !self.battery {
            return Vec::new();
        }
        let mut data = self.ram.clone();
        if self.mbc == 3 {
            data.extend(self.rtc_base.to_le_bytes());
        }
        data
    }

    pub fn read(&self, addr: u16) -> u8 {
        let a = addr as usize;
        match addr >> 13 {
            0 | 1 => {
                let bank = if self.mbc == 1 && self.mode {
                    self.upper << 5
                } else {
                    0
                };
                self.rom[(bank << 14 | a) % self.rom.len()]
            }
            2 | 3 => {
                let bank = if self.mbc == 1 {
                    self.upper << 5 | self.bank
                } else {
                    self.bank
                };
                self.rom[(bank << 14 | a & 0x3FFF) % self.rom.len()]
            }
            _ if !self.ram_on => 0xFF,
            _ if self.mbc == 3 && self.upper & 8 != 0 => self.rtc[self.upper & 7],
            _ if self.ram.is_empty() => 0xFF,
            _ if self.mbc == 2 => self.ram[self.ram_addr(addr)] | 0xF0,
            _ => self.ram[self.ram_addr(addr)],
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let v = val as usize;
        match (self.mbc, addr >> 13) {
            (2, 0 | 1) if addr & 0x100 != 0 => self.bank = (v & 0x0F).max(1),
            (1 | 3 | 5, 0) | (2, 0 | 1) => self.ram_on = v & 0x0F == 0x0A,
            (1, 1) => self.bank = (v & 0x1F).max(1),
            (3, 1) => self.bank = v.max(1),
            (5, 1) if addr & 0x1000 == 0 => self.bank = self.bank & 0x100 | v,
            (5, 1) => self.bank = self.bank & 0xFF | (v & 1) << 8,
            (1, 2) => self.upper = v & 3,
            (3 | 5, 2) => self.upper = v & 0x0F,
            (1, 3) => self.mode = v & 1 != 0,
            (3, 3) => {
                let t = now().saturating_sub(self.rtc_base);
                let days = t / 86400;
                self.rtc[0] = (t % 60) as u8;
                self.rtc[1] = (t / 60 % 60) as u8;
                self.rtc[2] = (t / 3600 % 24) as u8;
                self.rtc[3] = days as u8;
                self.rtc[4] = (days >> 8) as u8 & 1 | ((days > 511) as u8) << 7;
            }
            (3, 5) if self.ram_on && self.upper & 8 != 0 => {
                self.rtc[self.upper & 7] = val;
                let r = self.rtc.map(u64::from);
                let t = r[0] + r[1] * 60 + r[2] * 3600 + (r[3] | (r[4] & 1) << 8) * 86400;
                self.rtc_base = now().saturating_sub(t);
            }
            (_, 5) if self.ram_on && !self.ram.is_empty() => {
                let i = self.ram_addr(addr);
                self.ram[i] = val;
            }
            _ => {}
        }
    }

    fn ram_addr(&self, addr: u16) -> usize {
        let bank = if self.mbc == 1 && !self.mode {
            0
        } else {
            self.upper
        };
        (bank << 13 | addr as usize & 0x1FFF) % self.ram.len()
    }
}
