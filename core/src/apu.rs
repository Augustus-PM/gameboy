const MASK: [u8; 22] = [
    0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF, 0xBF, 0xFF,
    0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00,
];
const DUTY: [u8; 4] = [0x01, 0x81, 0x87, 0x7E];

#[derive(Clone, Copy)]
struct Channel {
    on: bool,
    length: u16,
    timer: i32,
    pos: u8,
    volume: u8,
    env: u8,
}

pub struct Apu {
    reg: [u8; 0x30],
    ch: [Channel; 4],
    power: bool,
    step: u8,
    div_bit: bool,
    shadow: u16,
    sweep_timer: u8,
    sweep_on: bool,
    lfsr: u16,
    rate: u32,
    phase: u32,
    sum: [u32; 2],
    count: u32,
    cap: [f32; 2],
    pub samples: Vec<i16>,
}

impl Apu {
    pub fn new(rate: u32) -> Self {
        let mut reg = [0; 0x30];
        reg[0x14] = 0x77;
        reg[0x15] = 0xF3;
        let ch = Channel {
            on: false,
            length: 0,
            timer: 0,
            pos: 0,
            volume: 0,
            env: 0,
        };
        Apu {
            reg,
            ch: [ch; 4],
            power: true,
            step: 0,
            div_bit: false,
            shadow: 0,
            sweep_timer: 0,
            sweep_on: false,
            lfsr: 0,
            rate,
            phase: 0,
            sum: [0; 2],
            count: 0,
            cap: [0.0; 2],
            samples: Vec::new(),
        }
    }

    pub fn tick(&mut self, div: u16) {
        let bit = div & 0x1000 != 0;
        if self.power && self.div_bit && !bit {
            self.sequence();
        }
        self.div_bit = bit;
        let (nr50, nr51) = (self.reg[0x14] as u32, self.reg[0x15]);
        for c in 0..4 {
            let period = self.period(c);
            let ch = &mut self.ch[c];
            ch.timer -= 4;
            while ch.timer <= 0 {
                ch.timer += period;
                ch.pos = (ch.pos + 1) & 31;
                if c == 3 {
                    let bit = (self.lfsr ^ self.lfsr >> 1) & 1;
                    self.lfsr = self.lfsr >> 1 | bit << 14;
                    if self.reg[0x11] & 8 != 0 {
                        self.lfsr = self.lfsr & !0x40 | bit << 6;
                    }
                }
            }
            let out = self.output(c);
            if nr51 & 0x10 << c != 0 {
                self.sum[0] += out * (1 + (nr50 >> 4 & 7));
            }
            if nr51 & 1 << c != 0 {
                self.sum[1] += out * (1 + (nr50 & 7));
            }
        }
        self.count += 1;
        self.phase += self.rate;
        if self.phase >= 1 << 20 {
            self.phase -= 1 << 20;
            for i in 0..2 {
                let x = self.sum[i] as f32 / self.count as f32 / 480.0;
                let y = x - self.cap[i];
                self.cap[i] = x - y * 0.996;
                self.samples.push((y * 32767.0) as i16);
            }
            self.sum = [0; 2];
            self.count = 0;
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        let i = addr as usize - 0xFF10;
        match i {
            0x16 => {
                let status = (0..4).fold(0, |v, c| v | (self.ch[c].on as u8) << c);
                (self.power as u8) << 7 | 0x70 | status
            }
            0x17..=0x1F => 0xFF,
            0x20.. => self.reg[i],
            _ => self.reg[i] | MASK[i],
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let i = addr as usize - 0xFF10;
        let (c, r) = (i / 5, i % 5);
        match i {
            0x16 => {
                let on = val & 0x80 != 0;
                if !on {
                    self.reg[..0x16].fill(0);
                    self.ch.iter_mut().for_each(|ch| ch.on = false);
                } else if !self.power {
                    self.step = 0;
                }
                return self.power = on;
            }
            0x17..=0x1F => return,
            0x20.. => return self.reg[i] = val,
            _ => {}
        }
        // Uzunluk sayaçları ses kapalıyken de yazılabilir.
        if c < 4 && r == 1 {
            let max = if c == 2 { 256 } else { 64 };
            self.ch[c].length = max - (val as u16 & (max - 1));
        }
        if !self.power {
            return;
        }
        let old = self.reg[i];
        self.reg[i] = val;
        match (c, r) {
            (2, 0) => self.ch[2].on &= val & 0x80 != 0,
            (0 | 1 | 3, 2) => self.ch[c].on &= val & 0xF8 != 0,
            (0..4, 4) => self.control(c, old, val),
            _ => {}
        }
    }

    fn control(&mut self, c: usize, old: u8, val: u8) {
        // Sıradaki adım uzunluk adımı değilken açılan uzunluk izni sayacı hemen bir azaltır.
        let odd = self.step & 1 != 0;
        if odd && old & 0x40 == 0 {
            self.clock_length(c);
        }
        if val & 0x80 == 0 {
            return;
        }
        let period = self.period(c);
        let dac = if c == 2 {
            self.reg[0x0A] & 0x80
        } else {
            self.reg[c * 5 + 2] & 0xF8
        };
        let ch = &mut self.ch[c];
        ch.on = dac != 0;
        if ch.length == 0 {
            ch.length = if c == 2 { 256 } else { 64 } - (odd && val & 0x40 != 0) as u16;
        }
        ch.timer = period;
        ch.volume = self.reg[c * 5 + 2] >> 4;
        ch.env = self.reg[c * 5 + 2] & 7;
        match c {
            0 => {
                self.shadow = self.freq(0);
                self.sweep_timer = self.sweep_period();
                self.sweep_on = self.reg[0] & 0x77 != 0;
                if self.reg[0] & 7 != 0 {
                    self.sweep_calc();
                }
            }
            2 => ch.pos = 0,
            3 => self.lfsr = 0x7FFF,
            _ => {}
        }
    }

    fn sequence(&mut self) {
        if self.step & 1 == 0 {
            (0..4).for_each(|c| self.clock_length(c));
        }
        if self.step & 3 == 2 {
            if self.sweep_timer > 1 {
                self.sweep_timer -= 1;
            } else {
                self.sweep_timer = self.sweep_period();
                if self.sweep_on && self.reg[0] & 0x70 != 0 {
                    let freq = self.sweep_calc();
                    if freq < 2048 && self.reg[0] & 7 != 0 {
                        self.shadow = freq;
                        self.reg[3] = freq as u8;
                        self.reg[4] = self.reg[4] & 0xF8 | (freq >> 8) as u8;
                        self.sweep_calc();
                    }
                }
            }
        }
        if self.step == 7 {
            for c in [0, 1, 3] {
                let nr2 = self.reg[c * 5 + 2];
                let ch = &mut self.ch[c];
                if ch.env > 1 {
                    ch.env -= 1;
                } else if nr2 & 7 != 0 {
                    ch.env = nr2 & 7;
                    if nr2 & 8 != 0 && ch.volume < 15 {
                        ch.volume += 1;
                    } else if nr2 & 8 == 0 && ch.volume > 0 {
                        ch.volume -= 1;
                    }
                }
            }
        }
        self.step = (self.step + 1) & 7;
    }

    fn clock_length(&mut self, c: usize) {
        let ch = &mut self.ch[c];
        if self.reg[c * 5 + 4] & 0x40 != 0 && ch.length > 0 {
            ch.length -= 1;
            ch.on &= ch.length > 0;
        }
    }

    fn sweep_period(&self) -> u8 {
        match self.reg[0] >> 4 & 7 {
            0 => 8,
            period => period,
        }
    }

    // Taşma denetimi, hesaplanan frekans yazılmasa bile kanal 1'i kapatır.
    fn sweep_calc(&mut self) -> u16 {
        let delta = self.shadow >> (self.reg[0] & 7);
        let freq = if self.reg[0] & 8 != 0 {
            self.shadow - delta
        } else {
            self.shadow + delta
        };
        self.ch[0].on &= freq < 2048;
        freq
    }

    fn freq(&self, c: usize) -> u16 {
        self.reg[c * 5 + 3] as u16 | (self.reg[c * 5 + 4] as u16 & 7) << 8
    }

    fn period(&self, c: usize) -> i32 {
        let nr43 = self.reg[0x11] as i32;
        match c {
            2 => (2048 - self.freq(c) as i32) * 2,
            3 if nr43 & 7 == 0 => 8 << (nr43 >> 4),
            3 => (nr43 & 7) * 16 << (nr43 >> 4),
            _ => (2048 - self.freq(c) as i32) * 4,
        }
    }

    fn output(&self, c: usize) -> u32 {
        let ch = &self.ch[c];
        let pos = ch.pos as usize;
        let level = match c {
            _ if !ch.on => 0,
            2 => {
                let nibble = self.reg[0x20 + pos / 2] >> (4 - pos % 2 * 4) & 0x0F;
                nibble >> [4, 0, 1, 2][(self.reg[0x0C] >> 5 & 3) as usize]
            }
            3 => (!self.lfsr & 1) as u8 * ch.volume,
            _ => (DUTY[(self.reg[c * 5 + 1] >> 6) as usize] >> (pos & 7) & 1) * ch.volume,
        };
        level as u32
    }
}
