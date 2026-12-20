use gb_engine::{CAMERA, Engine};

const X: u8 = 40;
const RESET: u8 = 0;
const READY: u8 = 1;
const PLAY: u8 = 2;
const OVER: u8 = 3;
const BLANK: &str = "         ";

const GLIDE: [&str; 16] = [
    "................",
    "................",
    "......33333.....",
    "....332222233...",
    "...32222221113..",
    "..323333221313..",
    "..331111321113..",
    "3322311132223333",
    "3222233322223223",
    ".32222222222333.",
    "..322111112223..",
    "..32111111223...",
    "...321111223....",
    "....3333333.....",
    "................",
    "................",
];
const FLAP: [&str; 16] = [
    "................",
    "................",
    "......33333.....",
    "....332222233...",
    "...32222221113..",
    "..322222221313..",
    "..322222221113..",
    "3322222222223333",
    "3222333322223223",
    ".32311113222333.",
    "..323111312223..",
    "..32133311223...",
    "...321111223....",
    "....3333333.....",
    "................",
    "................",
];
const BODY: &str = "..31122222222222222233..";
const SEAM: &str = "..33333333333333333333..";
const PIPE: [&str; 8] = [BODY, BODY, BODY, BODY, BODY, BODY, BODY, SEAM];
const EDGE: &str = "333333333333333333333333";
const BAND: &str = "311122222222222222222233";
const BOLT: &str = "311122322222222223222233";
const RIM: [&str; 8] = [EDGE, BAND, BAND, BOLT, BOLT, BAND, BAND, EDGE];
#[rustfmt::skip]
const SOIL: [&str; 8] = [
    "33333333",
    "11111111",
    "22122212",
    "21222122",
    "12221222",
    "22212221",
    "33333333",
    "........",
];

fn rom() -> Vec<u8> {
    let mut e = Engine::new("PIRPIR");
    let glide = e.tiles(&GLIDE);
    let flap = e.tiles(&FLAP);
    let pipe = e.tiles(&PIPE);
    let rim = e.tiles(&RIM);
    let soil = e.tiles(&SOIL);
    let mut columns = Vec::new();
    for part in 0..3 {
        for top in 1..=8 {
            columns.extend((0..15).map(|row| match row {
                _ if (top..top + 6).contains(&row) => 0,
                _ if row + 1 == top || row == top + 6 => rim + part,
                _ => pipe + part,
            }));
            columns.push(soil);
        }
    }
    columns.extend([0; 15]);
    columns.push(soil);
    let table = e.data(&columns);

    let [state, timer, step, index, spacing, armed, y, vy, score] = [(); 9].map(|_| e.var());
    let best = e.saved();
    e.panel(2);
    e.text(0, 1, "SKOR 0000 REKOR 0000");
    e.number(16, 1, best);
    e.frame(|g| {
        g.if_eq(state, RESET, |g| {
            g.if_eq(timer, 0, |g| {
                g.set(CAMERA, 0);
                g.set(step, 0);
                g.set(index, 24);
                g.set(spacing, 8);
                g.set(armed, 0);
                g.set16(y, 56 << 8);
                g.set16(vy, 0);
                g.set16(score, 0);
                g.number(5, 1, score);
                g.text(9, 0, BLANK);
            });
            g.add(CAMERA, 8);
            g.column(table, index);
            g.add(timer, 1);
            g.if_eq(timer, 32, |g| {
                g.set(state, READY);
                g.text(9, 0, "A: ZIPLA");
            });
        });
        g.if_eq(state, READY, |g| {
            g.if_pressed(|g| {
                g.set(state, PLAY);
                g.text(9, 0, BLANK);
            });
        });
        g.if_eq(state, PLAY, |g| {
            g.if_pressed(|g| {
                g.set16(vy, -0x240i16 as u16);
                g.sound(0x10, &[0x16, 0xAC, 0xA2, 0x72, 0xC6]);
            });
            g.add16(vy, 0x20);
            g.add16_var(y, vy);
            g.if_ge(y.hi(), 200, |g| g.set16(y, 0));
            g.add(CAMERA, 1);
            g.add(step, 1);
            g.if_eq(step, 8, |g| {
                g.set(step, 0);
                g.add(index, 8);
                g.if_ge(index, 24, |g| g.set(index, 24));
                g.add(spacing, 1);
                g.if_eq(spacing, 11, |g| {
                    g.set(spacing, 0);
                    g.random(index, 7);
                });
                g.if_eq(spacing, 7, |g| {
                    g.if_eq(armed, 1, |g| {
                        g.count(score);
                        g.number(5, 1, score);
                        g.sound(0x16, &[0x80, 0xC1, 0x9D, 0x87]);
                    });
                    g.set(armed, 1);
                });
                g.column(table, index);
            });
            for (dx, dy) in [(2, 4), (13, 4), (2, 13), (13, 13)] {
                g.if_solid(X, dx, y.hi(), dy, |g| g.set(state, OVER));
            }
            g.if_eq(state, OVER, |g| {
                g.set(timer, 0);
                g.text(9, 0, "A: TEKRAR");
                g.sound(0x10, &[0x1C, 0x80, 0xF1, 0x08, 0x87]);
                g.if_greater16(score, best, |g| {
                    g.copy16(best, score);
                    g.number(16, 1, best);
                });
            });
        });
        g.if_eq(state, OVER, |g| {
            g.add(timer, 1);
            g.if_ge(timer, 31, |g| {
                g.set(timer, 30);
                g.if_pressed(|g| {
                    g.set(state, RESET);
                    g.set(timer, 0);
                });
            });
        });
        g.sprite(0, glide, X, y.hi());
        g.if_ge(vy.hi(), 0x80, |g| g.sprite(0, flap, X, y.hi()));
    })
}

fn main() {
    std::fs::write("pirpir.gb", rom()).expect("ROM yazılamadı");
}

#[test]
fn bot() {
    use gb_core::{A, GameBoy};
    let mut gb = GameBoy::new(rom(), &[], 48000).unwrap();
    for _ in 0..60 {
        gb.run_frame(0);
    }
    let mut buttons = A;
    for _ in 0..3600 {
        gb.run_frame(buttons);
        let y = gb.peek(0xFE00) as usize - 16;
        let tile = |x: usize, row: usize| gb.peek(0x9800 + (row * 32 + x % 32) as u16);
        let ahead = (gb.peek(0xFF43) as usize + 40) / 8;
        let pipe = (ahead..ahead + 16).find(|&x| tile(x, 0) != 0);
        let top = pipe.map_or(4, |x| (0..15).find(|&row| tile(x, row) == 0).unwrap());
        buttons = if y >= top * 8 + 26 && buttons == 0 {
            A
        } else {
            0
        };
    }
    for _ in 0..120 {
        gb.run_frame(0);
    }
    let save = gb.save_data();
    let record = u16::from_le_bytes([save[1], save[2]]);
    assert!(record >= 0x30, "rekor {record:04x}");
}
