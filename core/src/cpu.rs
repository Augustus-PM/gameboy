use crate::bus::Bus;

pub struct Cpu {
    pub r: [u8; 6],
    a: u8,
    f: u8,
    sp: u16,
    pc: u16,
    ime: bool,
    ei: bool,
    halted: bool,
    halt_bug: bool,
    locked: bool,
}

impl Cpu {
    pub fn new() -> Self {
        Cpu {
            r: [0x00, 0x13, 0x00, 0xD8, 0x01, 0x4D],
            a: 0x01,
            f: 0xB0,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ei: false,
            halted: false,
            halt_bug: false,
            locked: false,
        }
    }

    pub fn step(&mut self, bus: &mut Bus) {
        if self.locked {
            return bus.tick();
        }
        // HALT'ta da her M-cycle bu okuma yapılır ve atılır.
        let op = bus.read(self.pc);
        let pending = bus.ie & bus.iflag;
        if pending != 0 {
            self.halted = false;
            if self.ime {
                self.ime = false;
                bus.tick();
                self.push(bus, self.pc);
                let bit = pending.trailing_zeros() as u16;
                bus.iflag &= !(1 << bit);
                self.pc = 0x40 + 8 * bit;
                return;
            }
        }
        if self.halted {
            return;
        }
        // EI, kendisinden sonraki komutun ardından etkili olur.
        self.ime |= self.ei;
        self.ei = false;
        if self.halt_bug {
            self.halt_bug = false;
        } else {
            self.pc = self.pc.wrapping_add(1);
        }
        self.execute(bus, op);
    }

    fn execute(&mut self, bus: &mut Bus, op: u8) {
        let (x, y, z, p, q) = (op >> 6, op >> 3 & 7, op & 7, op >> 4 & 3, op >> 3 & 1);
        match (x, z) {
            (1, _) if op == 0x76 => {
                // IME=0 iken kesme zaten bekliyorsa HALT durmaz, sonraki bayt iki kez okunur.
                if bus.ie & bus.iflag != 0 && !self.ime {
                    self.halt_bug = true;
                } else {
                    self.halted = true;
                }
            }
            (1, _) => {
                let v = self.get(bus, z);
                self.set(bus, y, v);
            }
            (2, _) => {
                let v = self.get(bus, z);
                self.alu(y, v);
            }
            (0, 0) => match y {
                0 | 2 => {}
                1 => {
                    let addr = self.fetch16(bus);
                    bus.write(addr, self.sp as u8);
                    bus.write(addr.wrapping_add(1), (self.sp >> 8) as u8);
                }
                _ => {
                    let e = self.fetch(bus) as i8 as u16;
                    if y == 3 || self.cond(y & 3) {
                        self.pc = self.pc.wrapping_add(e);
                        bus.tick();
                    }
                }
            },
            (0, 1) if q == 0 => {
                let v = self.fetch16(bus);
                self.set_rp(p, v);
            }
            (0, 1) => {
                let (hl, v) = (self.rp(2), self.rp(p));
                let (r, carry) = hl.overflowing_add(v);
                let half = (hl & 0xFFF) + (v & 0xFFF) > 0xFFF;
                self.flags(self.f & 0x80 != 0, false, half, carry);
                self.set_rp(2, r);
                bus.tick();
            }
            (0, 2) => {
                let addr = self.rp(p.min(2));
                if q == 0 {
                    bus.write(addr, self.a);
                } else {
                    self.a = bus.read(addr);
                }
                if p == 2 {
                    self.set_rp(2, addr.wrapping_add(1));
                } else if p == 3 {
                    self.set_rp(2, addr.wrapping_sub(1));
                }
            }
            (0, 3) => {
                let v = self.rp(p);
                self.set_rp(
                    p,
                    if q == 0 {
                        v.wrapping_add(1)
                    } else {
                        v.wrapping_sub(1)
                    },
                );
                bus.tick();
            }
            (0, 4) => {
                let v = self.get(bus, y).wrapping_add(1);
                self.flags(v == 0, false, v & 0x0F == 0, self.f & 0x10 != 0);
                self.set(bus, y, v);
            }
            (0, 5) => {
                let v = self.get(bus, y).wrapping_sub(1);
                self.flags(v == 0, true, v & 0x0F == 0x0F, self.f & 0x10 != 0);
                self.set(bus, y, v);
            }
            (0, 6) => {
                let v = self.fetch(bus);
                self.set(bus, y, v);
            }
            (0, _) => match y {
                0..=3 => {
                    // RLCA, RRCA, RLA ve RRA, CB'li karşılıklarının aksine Z'yi sıfırlar.
                    self.a = self.rot(y, self.a);
                    self.f &= 0x10;
                }
                4 => {
                    let (n, h, c) = (self.f & 0x40 != 0, self.f & 0x20 != 0, self.f & 0x10 != 0);
                    let mut adj = 0;
                    if h || !n && self.a & 0x0F > 9 {
                        adj = 0x06;
                    }
                    let carry = c || !n && self.a > 0x99;
                    if carry {
                        adj |= 0x60;
                    }
                    self.a = if n {
                        self.a.wrapping_sub(adj)
                    } else {
                        self.a.wrapping_add(adj)
                    };
                    self.flags(self.a == 0, n, false, carry);
                }
                5 => {
                    self.a = !self.a;
                    self.f |= 0x60;
                }
                6 => self.f = self.f & 0x80 | 0x10,
                _ => self.f = (self.f ^ 0x10) & 0x90,
            },
            (_, 0) => match y {
                0..=3 => {
                    bus.tick();
                    if self.cond(y) {
                        self.ret(bus);
                    }
                }
                4 => {
                    let addr = 0xFF00 | self.fetch(bus) as u16;
                    bus.write(addr, self.a);
                }
                5 => {
                    self.sp = self.sp_plus(bus);
                    bus.tick();
                }
                6 => {
                    let addr = 0xFF00 | self.fetch(bus) as u16;
                    self.a = bus.read(addr);
                }
                _ => {
                    let v = self.sp_plus(bus);
                    self.set_rp(2, v);
                }
            },
            (_, 1) if q == 0 => {
                let v = self.pop(bus);
                if p == 3 {
                    [self.a, self.f] = (v & 0xFFF0).to_be_bytes();
                } else {
                    self.set_rp(p, v);
                }
            }
            (_, 1) => match p {
                0 => self.ret(bus),
                1 => {
                    self.ret(bus);
                    self.ime = true;
                }
                2 => self.pc = self.rp(2),
                _ => {
                    self.sp = self.rp(2);
                    bus.tick();
                }
            },
            (_, 2) => match y {
                0..=3 => {
                    let addr = self.fetch16(bus);
                    if self.cond(y) {
                        self.pc = addr;
                        bus.tick();
                    }
                }
                4 => bus.write(0xFF00 | self.r[1] as u16, self.a),
                5 => {
                    let addr = self.fetch16(bus);
                    bus.write(addr, self.a);
                }
                6 => self.a = bus.read(0xFF00 | self.r[1] as u16),
                _ => {
                    let addr = self.fetch16(bus);
                    self.a = bus.read(addr);
                }
            },
            (_, 3) => match y {
                0 => {
                    self.pc = self.fetch16(bus);
                    bus.tick();
                }
                1 => self.cb(bus),
                6 => {
                    self.ime = false;
                    self.ei = false;
                }
                7 => self.ei = true,
                _ => self.locked = true,
            },
            (_, 4) if y < 4 => self.call(bus, self.cond(y)),
            (_, 5) if q == 0 => {
                let v = if p == 3 {
                    u16::from_be_bytes([self.a, self.f])
                } else {
                    self.rp(p)
                };
                self.push(bus, v);
            }
            (_, 5) if p == 0 => self.call(bus, true),
            (_, 4 | 5) => self.locked = true,
            (_, 6) => {
                let v = self.fetch(bus);
                self.alu(y, v);
            }
            _ => {
                self.push(bus, self.pc);
                self.pc = y as u16 * 8;
            }
        }
    }

    fn cb(&mut self, bus: &mut Bus) {
        let op = self.fetch(bus);
        let (x, y, z) = (op >> 6, op >> 3 & 7, op & 7);
        let v = self.get(bus, z);
        let r = match x {
            0 => self.rot(y, v),
            1 => return self.flags(v & 1 << y == 0, false, true, self.f & 0x10 != 0),
            2 => v & !(1 << y),
            _ => v | 1 << y,
        };
        self.set(bus, z, r);
    }

    fn rot(&mut self, y: u8, v: u8) -> u8 {
        let c = self.f >> 4 & 1;
        let (r, carry) = match y {
            0 => (v.rotate_left(1), v >> 7),
            1 => (v.rotate_right(1), v & 1),
            2 => (v << 1 | c, v >> 7),
            3 => (v >> 1 | c << 7, v & 1),
            4 => (v << 1, v >> 7),
            5 => (v >> 1 | v & 0x80, v & 1),
            6 => (v.rotate_left(4), 0),
            _ => (v >> 1, v & 1),
        };
        self.flags(r == 0, false, false, carry != 0);
        r
    }

    fn alu(&mut self, y: u8, v: u8) {
        let a = self.a;
        let c = if y == 1 || y == 3 { self.f >> 4 & 1 } else { 0 };
        match y {
            0 | 1 => {
                let r = a as u16 + v as u16 + c as u16;
                self.flags(
                    r as u8 == 0,
                    false,
                    (a & 0x0F) + (v & 0x0F) + c > 0x0F,
                    r > 0xFF,
                );
                self.a = r as u8;
            }
            2 | 3 | 7 => {
                let r = (a as u16).wrapping_sub(v as u16 + c as u16);
                self.flags(r as u8 == 0, true, a & 0x0F < (v & 0x0F) + c, r > 0xFF);
                if y != 7 {
                    self.a = r as u8;
                }
            }
            4 => {
                self.a &= v;
                self.flags(self.a == 0, false, true, false);
            }
            _ => {
                self.a = if y == 5 { a ^ v } else { a | v };
                self.flags(self.a == 0, false, false, false);
            }
        }
    }

    // ADD SP,e ve LD HL,SP+e: H ile C alt baytın işaretsiz toplamından çıkar.
    fn sp_plus(&mut self, bus: &mut Bus) -> u16 {
        let e = self.fetch(bus) as i8 as u16;
        let half = (self.sp & 0x0F) + (e & 0x0F) > 0x0F;
        self.flags(false, false, half, (self.sp & 0xFF) + (e & 0xFF) > 0xFF);
        bus.tick();
        self.sp.wrapping_add(e)
    }

    fn flags(&mut self, z: bool, n: bool, h: bool, c: bool) {
        self.f = (z as u8) << 7 | (n as u8) << 6 | (h as u8) << 5 | (c as u8) << 4;
    }

    fn cond(&self, c: u8) -> bool {
        let flag = self.f & if c < 2 { 0x80 } else { 0x10 } != 0;
        flag == (c & 1 != 0)
    }

    fn fetch(&mut self, bus: &mut Bus) -> u8 {
        let v = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn fetch16(&mut self, bus: &mut Bus) -> u16 {
        let lo = self.fetch(bus);
        u16::from_be_bytes([self.fetch(bus), lo])
    }

    fn get(&mut self, bus: &mut Bus, i: u8) -> u8 {
        match i {
            6 => bus.read(self.rp(2)),
            7 => self.a,
            _ => self.r[i as usize],
        }
    }

    fn set(&mut self, bus: &mut Bus, i: u8, v: u8) {
        match i {
            6 => bus.write(self.rp(2), v),
            7 => self.a = v,
            _ => self.r[i as usize] = v,
        }
    }

    fn rp(&self, p: u8) -> u16 {
        let i = p as usize * 2;
        if p == 3 {
            self.sp
        } else {
            u16::from_be_bytes([self.r[i], self.r[i + 1]])
        }
    }

    fn set_rp(&mut self, p: u8, v: u16) {
        let i = p as usize * 2;
        if p == 3 {
            self.sp = v;
        } else {
            [self.r[i], self.r[i + 1]] = v.to_be_bytes();
        }
    }

    fn push(&mut self, bus: &mut Bus, v: u16) {
        bus.tick();
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, (v >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, v as u8);
    }

    fn pop(&mut self, bus: &mut Bus) -> u16 {
        let lo = bus.read(self.sp);
        let hi = bus.read(self.sp.wrapping_add(1));
        self.sp = self.sp.wrapping_add(2);
        u16::from_be_bytes([hi, lo])
    }

    fn ret(&mut self, bus: &mut Bus) {
        self.pc = self.pop(bus);
        bus.tick();
    }

    fn call(&mut self, bus: &mut Bus, taken: bool) {
        let addr = self.fetch16(bus);
        if taken {
            self.push(bus, self.pc);
            self.pc = addr;
        }
    }
}
