const SHADES: [u32; 4] = [0xFFFFFFFF, 0xFFAAAAAA, 0xFF555555, 0xFF000000];

pub struct Ppu {
    vram: [u8; 0x2000],
    oam: [u8; 0xA0],
    reg: [u8; 12],
    dot: u16,
    mode: u8,
    win_line: usize,
    win_on: bool,
    stat_line: bool,
    back: Vec<u32>,
    pub front: Vec<u32>,
}

fn color(vram: &[u8], addr: usize, bit: usize) -> usize {
    (vram[addr] >> bit & 1 | (vram[addr + 1] >> bit & 1) << 1) as usize
}

impl Ppu {
    pub fn new() -> Self {
        let mut reg = [0; 12];
        reg[0] = 0x91;
        reg[7] = 0xFC;
        Ppu {
            vram: [0; 0x2000],
            oam: [0; 0xA0],
            reg,
            dot: 0,
            mode: 0,
            win_line: 0,
            win_on: false,
            stat_line: false,
            back: vec![SHADES[0]; 160 * 144],
            front: vec![SHADES[0]; 160 * 144],
        }
    }

    pub fn tick(&mut self) -> u8 {
        if self.reg[0] & 0x80 == 0 {
            return 0;
        }
        let mut irq = 0;
        self.dot += 4;
        if self.dot == 456 {
            self.dot = 0;
            self.reg[4] = (self.reg[4] + 1) % 154;
            if self.reg[4] == 144 {
                irq = 1;
                self.front.copy_from_slice(&self.back);
            } else if self.reg[4] == 0 {
                self.win_line = 0;
                self.win_on = false;
            }
        }
        let mode = match (self.reg[4], self.dot) {
            (144.., _) => 1,
            (_, 0..80) => 2,
            (_, 80..252) => 3,
            _ => 0,
        };
        if mode == 0 && self.mode == 3 {
            self.draw_line();
        }
        self.mode = mode;
        let [_, stat, _, _, ly, lyc, ..] = self.reg;
        let line = stat & 0x40 != 0 && ly == lyc || mode < 3 && stat & (8 << mode) != 0;
        if line && !self.stat_line {
            irq |= 2;
        }
        self.stat_line = line;
        irq
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0x8000..=0x9FFF => self.vram[addr as usize & 0x1FFF],
            0xFE00..=0xFE9F => self.oam[addr as usize & 0xFF],
            0xFF41 => self.reg[1] | 0x80 | self.mode | ((self.reg[4] == self.reg[5]) as u8) << 2,
            _ => self.reg[addr as usize & 0x0F],
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0x8000..=0x9FFF => self.vram[addr as usize & 0x1FFF] = val,
            0xFE00..=0xFE9F => self.oam[addr as usize & 0xFF] = val,
            0xFF40 => {
                if val & 0x80 == 0 {
                    self.reg[4] = 0;
                    self.dot = 0;
                    self.mode = 0;
                    self.win_line = 0;
                    self.win_on = false;
                    self.stat_line = false;
                    self.front.fill(SHADES[0]);
                }
                self.reg[0] = val;
            }
            0xFF41 => self.reg[1] = val & 0x78,
            0xFF44 => {}
            _ => self.reg[addr as usize & 0x0F] = val,
        }
    }

    fn draw_line(&mut self) {
        let [lcdc, _, scy, scx, ly, _, _, bgp, obp0, obp1, wy, wx] = self.reg.map(usize::from);
        self.win_on |= wy == ly;
        let window = lcdc & 0x21 == 0x21 && self.win_on && wx < 167;
        let mut line = [0; 160];
        if lcdc & 1 != 0 {
            for (x, c) in line.iter_mut().enumerate() {
                let (map, px, py) = if window && x + 7 >= wx {
                    (lcdc & 0x40, x + 7 - wx, self.win_line)
                } else {
                    (lcdc & 0x08, (x + scx) & 255, (ly + scy) & 255)
                };
                let map = if map != 0 { 0x1C00 } else { 0x1800 };
                let tile = self.vram[map + py / 8 * 32 + px / 8] as usize;
                let base = if lcdc & 0x10 != 0 || tile > 127 {
                    0
                } else {
                    0x1000
                };
                *c = color(&self.vram, base + tile * 16 + py % 8 * 2, 7 - px % 8);
            }
        }
        self.win_line += window as usize;
        let out = &mut self.back[ly * 160..][..160];
        for (x, c) in line.iter().enumerate() {
            out[x] = SHADES[bgp >> (c * 2) & 3];
        }
        if lcdc & 2 == 0 {
            return;
        }
        let h = if lcdc & 4 != 0 { 16 } else { 8 };
        let on_line = |s: &&[u8]| (ly + 16).wrapping_sub(s[0] as usize) < h;
        let mut sprites: Vec<_> = self.oam.chunks(4).filter(on_line).take(10).collect();
        sprites.sort_by_key(|s| s[1]);
        for s in sprites.iter().rev() {
            let [y, x, tile, flags] = [s[0], s[1], s[2], s[3]].map(usize::from);
            let row = ly + 16 - y;
            let row = if flags & 0x40 != 0 { h - 1 - row } else { row };
            let addr = (if h == 16 { tile & 0xFE } else { tile }) * 16 + row * 2;
            let pal = if flags & 0x10 != 0 { obp1 } else { obp0 };
            for i in 0..8 {
                let c = color(&self.vram, addr, if flags & 0x20 != 0 { i } else { 7 - i });
                let px = (x + i).wrapping_sub(8);
                if c != 0 && px < 160 {
                    // Arka planın arkasındaki sprite pikseli, alttaki sprite'ı yine de örter.
                    out[px] = SHADES[if flags & 0x80 != 0 && line[px] != 0 {
                        bgp >> (line[px] * 2)
                    } else {
                        pal >> (c * 2)
                    } & 3];
                }
            }
        }
    }
}
