pub struct Timer {
    pub div: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    overflow: bool,
    loading: bool,
}

impl Timer {
    pub fn new() -> Self {
        Timer {
            div: 0xABCC,
            tima: 0,
            tma: 0,
            tac: 0,
            overflow: false,
            loading: false,
        }
    }

    pub fn tick(&mut self) -> bool {
        // Taşan TIMA 1 M-cycle 0 kalır, TMA ancak ondan sonra yüklenir.
        self.loading = self.overflow;
        self.overflow = false;
        if self.loading {
            self.tima = self.tma;
        }
        self.update(self.div.wrapping_add(4), self.tac);
        self.loading
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.div >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            _ => self.tac | 0xF8,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF04 => self.update(0, self.tac),
            0xFF05 => {
                if !self.loading {
                    self.tima = val;
                    self.overflow = false;
                }
            }
            0xFF06 => {
                self.tma = val;
                if self.loading {
                    self.tima = val;
                }
            }
            _ => self.update(self.div, val),
        }
    }

    fn signal(&self) -> bool {
        let bit = [0x200, 0x08, 0x20, 0x80][(self.tac & 3) as usize];
        self.tac & 4 != 0 && self.div & bit != 0
    }

    // TIMA sinyalin düşen kenarında artar; DIV'e ya da TAC'a yazmak da bu kenarı üretebilir.
    fn update(&mut self, div: u16, tac: u8) {
        let old = self.signal();
        self.div = div;
        self.tac = tac;
        if old && !self.signal() {
            self.tima = self.tima.wrapping_add(1);
            self.overflow = self.tima == 0;
        }
    }
}
