use font8x8::legacy::BASIC_LEGACY;

const JP: u8 = 0xC3;
const JP_NZ: u8 = 0xC2;
const JP_Z: u8 = 0xCA;
const JP_NC: u8 = 0xD2;
const JP_C: u8 = 0xDA;
const HALT: u8 = 0x76;
const LD_A_N: u8 = 0x3E;
const LD_A_NN: u8 = 0xFA;
const LD_NN_A: u8 = 0xEA;
const LD_HL_NN: u8 = 0x21;
const LD_DE_NN: u8 = 0x11;
const LD_A_HL: u8 = 0x7E;
const LD_HL_A: u8 = 0x77;
const LD_HLI_A: u8 = 0x22;
const LD_A_BC: u8 = 0x0A;
const LD_B_H: u8 = 0x44;
const LD_C_L: u8 = 0x4D;
const LD_L_A: u8 = 0x6F;
const LD_H_N: u8 = 0x26;
const LD_A_H: u8 = 0x7C;
const INC_HL: u8 = 0x23;
const INC_BC: u8 = 0x03;
const ADD_HL_HL: u8 = 0x29;
const ADD_HL_DE: u8 = 0x19;
const ADD_A_N: u8 = 0xC6;
const ADC_A_N: u8 = 0xCE;
const ADD_A_HL: u8 = 0x86;
const ADC_A_HL: u8 = 0x8E;
const SUB_HL: u8 = 0x96;
const SBC_A_HL: u8 = 0x9E;
const AND_N: u8 = 0xE6;
const OR_L: u8 = 0xB5;
const XOR_A: u8 = 0xAF;
const CP_N: u8 = 0xFE;
const DAA: u8 = 0x27;
const RRCA: u8 = 0x0F;

/// Bellek adresi; yazmaçlar ve OAM da bununla yazılır.
#[derive(Clone, Copy)]
pub struct Var(pub u16);

impl Var {
    /// 2 baytlık değişkenin üst baytı.
    pub fn hi(self) -> Var {
        Var(self.0 + 1)
    }
}

/// Yatay kaydırma, 8 bit.
pub const CAMERA: Var = Var(0xC000);
const KEYS: Var = Var(0xC001);
const SEED: Var = Var(0xC003);

pub struct Engine {
    rom: Vec<u8>,
    vars: u16,
    saves: u16,
    tile: u8,
}

impl Engine {
    /// LCD'yi kapatır, belleği temizler, yazı tipini yükler, kayıt RAM'ini açar.
    pub fn new(title: &str) -> Self {
        let mut rom = vec![0; 0x150];
        rom[0x100..0x103].copy_from_slice(&[JP, 0x50, 0x01]);
        rom[0x134..0x134 + title.len()].copy_from_slice(title.as_bytes());
        rom[0x147] = 0x03;
        rom[0x149] = 0x02;
        let mut g = Engine {
            rom,
            vars: 0xC004,
            saves: 0xA001,
            tile: 0,
        };
        // LCD yalnızca VBlank'te kapatılır; başka zaman kapatmak gerçek ekrana zarar verir.
        g.op16(LD_A_NN, 0xFF44);
        g.emit(&[CP_N, 144]);
        g.op16(JP_NZ, 0x150);
        g.set(Var(0xFF40), 0);
        g.clear(0x8000, 0xA0);
        g.clear(0xC000, 0xE0);
        g.clear(0xFE00, 0xFF);
        let glyphs = BASIC_LEGACY[32..].iter().flatten();
        let font: Vec<u8> = glyphs.flat_map(|row| [row.reverse_bits(); 2]).collect();
        g.load(&font);
        g.set(Var(0x0000), 0x0A);
        g.compare(Var(0xA000), 0x5A, JP_Z, |g| {
            g.clear(0xA000, 0xC0);
            g.set(Var(0xA000), 0x5A);
        });
        g.write(0xFF47, &[0xE4, 0xD0]);
        g.set(Var(0xFF0F), 0);
        g.set(Var(0xFFFF), 1);
        g.set(Var(0xFF00), 0x10);
        g
    }

    /// Her kare çalışacak kodu ekler, 32 KB'lık ROM'u döner.
    pub fn frame(mut self, body: impl FnOnce(&mut Engine)) -> Vec<u8> {
        self.set(Var(0xFF40), 0xF7);
        let top = self.rom.len() as u16;
        // IME kapalıyken kesme zaten bekliyorsa HALT'tan sonraki bayt iki kez okunur;
        // tek baytlık XOR A bundan etkilenmez.
        self.emit(&[HALT, XOR_A]);
        self.op16(LD_NN_A, 0xFF0F);
        // FF00'da 0 basılı demektir: A'nın biti 1'den 0'a düştüğü karede fark 0xFF olur.
        self.op16(LD_HL_NN, KEYS.hi().0);
        self.op16(LD_A_NN, 0xFF00);
        self.emit(&[AND_N, 1, SUB_HL]);
        self.op16(LD_NN_A, KEYS.0);
        self.emit(&[ADD_A_HL, LD_HL_A]);
        body(&mut self);
        self.copy(Var(0xFF43), CAMERA);
        self.op16(JP, top);
        self.rom.resize(0x8000, 0);
        self.rom
    }

    /// 2 baytlık değişken.
    pub fn var(&mut self) -> Var {
        self.vars += 2;
        Var(self.vars - 2)
    }

    /// Pilli RAM'de duran 2 baytlık değişken.
    pub fn saved(&mut self) -> Var {
        self.saves += 2;
        Var(self.saves - 2)
    }

    /// Çizimi yükler, ilk karo numarasını döner. Karolar sütun sütun dizilir.
    pub fn tiles(&mut self, art: &[&str]) -> u8 {
        let mut pixels = Vec::new();
        for x in (0..art[0].len()).step_by(8) {
            for row in art {
                let shades = row.bytes().skip(x).take(8).map(|c| c.saturating_sub(b'0'));
                pixels.push(shades.clone().fold(0, |byte, s| byte << 1 | s & 1));
                pixels.push(shades.fold(0, |byte, s| byte << 1 | s >> 1));
            }
        }
        self.load(&pixels)
    }

    /// ROM'a tablo koyar, adresini döner.
    pub fn data(&mut self, bytes: &[u8]) -> u16 {
        self.jump(JP, |g| g.emit(bytes));
        (self.rom.len() - bytes.len()) as u16
    }

    pub fn set(&mut self, v: Var, n: u8) {
        self.write(v.0, &[n]);
    }

    pub fn set16(&mut self, v: Var, n: u16) {
        self.write(v.0, &n.to_le_bytes());
    }

    pub fn copy16(&mut self, to: Var, from: Var) {
        self.copy(to, from);
        self.copy(to.hi(), from.hi());
    }

    pub fn add(&mut self, v: Var, n: u8) {
        self.op16(LD_HL_NN, v.0);
        self.emit(&[LD_A_HL, ADD_A_N, n, LD_HL_A]);
    }

    pub fn add16(&mut self, v: Var, n: u16) {
        self.sum(v, n, &[]);
    }

    pub fn add16_var(&mut self, v: Var, w: Var) {
        self.op16(LD_HL_NN, v.0);
        self.op16(LD_A_NN, w.0);
        self.emit(&[ADD_A_HL, LD_HLI_A]);
        self.op16(LD_A_NN, w.hi().0);
        self.emit(&[ADC_A_HL, LD_HL_A]);
    }

    /// v = rastgele & mask
    pub fn random(&mut self, v: Var, mask: u8) {
        self.op16(LD_HL_NN, SEED.0);
        self.op16(LD_A_NN, 0xFF04);
        self.emit(&[ADD_A_HL; 5]);
        self.emit(&[LD_HL_A, RRCA, RRCA, RRCA, AND_N, mask]);
        self.op16(LD_NN_A, v.0);
    }

    /// Dört basamaklı BCD sayacı bir artırır.
    pub fn count(&mut self, v: Var) {
        self.sum(v, 1, &[DAA]);
    }

    pub fn if_eq(&mut self, v: Var, n: u8, body: impl FnOnce(&mut Engine)) {
        self.compare(v, n, JP_NZ, body);
    }

    pub fn if_ge(&mut self, v: Var, n: u8, body: impl FnOnce(&mut Engine)) {
        self.compare(v, n, JP_C, body);
    }

    /// 16 bitlik v, w'den büyükse çalışır.
    pub fn if_greater16(&mut self, v: Var, w: Var, body: impl FnOnce(&mut Engine)) {
        self.op16(LD_HL_NN, v.0);
        self.op16(LD_A_NN, w.0);
        self.emit(&[SUB_HL, INC_HL]);
        self.op16(LD_A_NN, w.hi().0);
        self.emit(&[SBC_A_HL]);
        self.jump(JP_NC, body);
    }

    /// A tuşuna bu karede basıldıysa çalışır.
    pub fn if_pressed(&mut self, body: impl FnOnce(&mut Engine)) {
        self.if_eq(KEYS, 0xFF, body);
    }

    /// Ekranın (x + dx, y + dy) noktasındaki arka plan karosu 0 değilse çalışır.
    pub fn if_solid(&mut self, x: u8, dx: u8, y: Var, dy: u8, body: impl FnOnce(&mut Engine)) {
        self.op16(LD_A_NN, y.0);
        self.emit(&[ADD_A_N, dy, AND_N, 0xF8, LD_L_A, LD_H_N, 0x98 >> 2]);
        self.emit(&[ADD_HL_HL, ADD_HL_HL]);
        self.op16(LD_A_NN, CAMERA.0);
        self.emit(&[ADD_A_N, x + dx, RRCA, RRCA, RRCA, AND_N, 0x1F]);
        self.emit(&[OR_L, LD_L_A, LD_A_HL, CP_N, 0]);
        self.jump(JP_Z, body);
    }

    /// 16×16: yan yana iki 8×16 sprite.
    pub fn sprite(&mut self, id: u8, tile: u8, x: u8, y: Var) {
        self.op16(LD_HL_NN, 0xFE00 + id as u16 * 8);
        for half in [0, 1] {
            self.op16(LD_A_NN, y.0);
            self.emit(&[ADD_A_N, 16, LD_HLI_A]);
            self.fill(&[x + 8 + half * 8, tile + half * 2, 0]);
        }
    }

    /// 16 karoyu ekranın hemen sağındaki sütuna çizer: (CAMERA / 8 + 20) % 32.
    pub fn column(&mut self, table: u16, index: Var) {
        self.op16(LD_A_NN, index.0);
        self.emit(&[LD_L_A, LD_H_N, 0]);
        self.emit(&[ADD_HL_HL; 4]);
        self.op16(LD_DE_NN, table);
        self.emit(&[ADD_HL_DE, LD_B_H, LD_C_L]);
        self.op16(LD_A_NN, CAMERA.0);
        self.emit(&[RRCA, RRCA, RRCA, ADD_A_N, 20, AND_N, 0x1F]);
        self.emit(&[LD_L_A, LD_H_N, 0x98]);
        self.op16(LD_DE_NN, 32);
        for _ in 0..16 {
            self.emit(&[LD_A_BC, INC_BC, LD_HL_A, ADD_HL_DE]);
        }
    }

    /// Alttaki sabit pencerenin satır sayısı.
    pub fn panel(&mut self, rows: u8) {
        self.write(0xFF4A, &[144 - rows * 8, 7]);
    }

    pub fn text(&mut self, x: u8, y: u8, s: &str) {
        let tiles: Vec<u8> = s.bytes().map(|c| c - 32).collect();
        self.write(0x9C00 + y as u16 * 32 + x as u16, &tiles);
    }

    /// Dört basamaklı BCD sayıyı yazar.
    pub fn number(&mut self, x: u8, y: u8, v: Var) {
        self.op16(LD_HL_NN, 0x9C00 + y as u16 * 32 + x as u16);
        for (byte, shift) in [(v.hi(), 4), (v.hi(), 0), (v, 4), (v, 0)] {
            self.op16(LD_A_NN, byte.0);
            self.emit(&[RRCA; 4][..shift]);
            self.emit(&[AND_N, 0x0F, ADD_A_N, 16, LD_HLI_A]);
        }
    }

    /// Ses yazmaçlarını 0xFF00 + reg adresinden başlayarak sırayla yazar.
    pub fn sound(&mut self, reg: u8, values: &[u8]) {
        self.write(0xFF00 + reg as u16, values);
    }

    fn emit(&mut self, bytes: &[u8]) {
        self.rom.extend(bytes);
    }

    fn op16(&mut self, op: u8, n: u16) {
        self.rom.push(op);
        self.rom.extend(n.to_le_bytes());
    }

    fn fill(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.emit(&[LD_A_N, byte, LD_HLI_A]);
        }
    }

    fn write(&mut self, at: u16, bytes: &[u8]) {
        self.op16(LD_HL_NN, at);
        self.fill(bytes);
    }

    fn copy(&mut self, to: Var, from: Var) {
        self.op16(LD_A_NN, from.0);
        self.op16(LD_NN_A, to.0);
    }

    fn clear(&mut self, from: u16, end: u8) {
        self.op16(LD_HL_NN, from);
        let top = self.rom.len() as u16;
        self.emit(&[XOR_A, LD_HLI_A, LD_A_H, CP_N, end]);
        self.op16(JP_NZ, top);
    }

    fn load(&mut self, pixels: &[u8]) -> u8 {
        let first = self.tile;
        self.write(0x8000 + first as u16 * 16, pixels);
        self.tile += (pixels.len() / 16 + 1) as u8 & 0xFE;
        first
    }

    fn sum(&mut self, v: Var, n: u16, adjust: &[u8]) {
        let [lo, hi] = n.to_le_bytes();
        self.op16(LD_HL_NN, v.0);
        self.emit(&[LD_A_HL, ADD_A_N, lo]);
        self.emit(adjust);
        self.emit(&[LD_HLI_A, LD_A_HL, ADC_A_N, hi]);
        self.emit(adjust);
        self.emit(&[LD_HL_A]);
    }

    fn compare(&mut self, v: Var, n: u8, skip: u8, body: impl FnOnce(&mut Engine)) {
        self.op16(LD_A_NN, v.0);
        self.emit(&[CP_N, n]);
        self.jump(skip, body);
    }

    fn jump(&mut self, op: u8, body: impl FnOnce(&mut Engine)) {
        self.op16(op, 0);
        let at = self.rom.len();
        body(self);
        let to = (self.rom.len() as u16).to_le_bytes();
        self.rom[at - 2..at].copy_from_slice(&to);
    }
}
