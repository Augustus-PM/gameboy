use gb_core::GameBoy;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../test-roms")
}

fn run(rom: &Path, seconds: u32) -> GameBoy {
    let mut gb = GameBoy::new(fs::read(rom).unwrap(), &[], 48000).unwrap();
    for _ in 0..seconds * 60 {
        gb.run_frame(0);
    }
    gb
}

fn screens(roms: &[&str], seconds: u32) -> Vec<String> {
    let differs = |rom: &&&str| {
        let rom = root().join(rom);
        let stem = rom.with_extension("").display().to_string();
        let mut png = PathBuf::from(format!("{stem}-dmg.png"));
        if !png.exists() {
            png = PathBuf::from(format!("{stem}-dmg-cgb.png"));
        }
        let mut decoder = png::Decoder::new(BufReader::new(File::open(png).unwrap()));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        let expected = buf[..info.buffer_size()]
            .iter()
            .step_by(info.color_type.samples());
        let gb = run(&rom, seconds);
        gb.frame().iter().map(|&p| p as u8).ne(expected.copied())
    };
    roms.iter().filter(differs).map(|r| r.to_string()).collect()
}

fn registers(dir: &str) -> Vec<String> {
    fs::read_dir(root().join(dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|rom| !rom.ends_with("multicart_rom_8Mb.gb"))
        .filter(|rom| run(rom, 10).registers() != [3, 5, 8, 13, 21, 34])
        .map(|rom| rom.display().to_string())
        .collect()
}

#[test]
fn cpu() {
    let failed = screens(&["blargg/cpu_instrs/cpu_instrs.gb"], 55);
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn timing() {
    let roms = [
        "blargg/instr_timing/instr_timing.gb",
        "blargg/mem_timing/mem_timing.gb",
        "blargg/mem_timing-2/mem_timing.gb",
        "blargg/halt_bug.gb",
    ];
    let mut failed = screens(&roms, 5);
    failed.extend(registers("mooneye-test-suite/acceptance/timer"));
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn ppu() {
    let failed = screens(&["dmg-acid2/dmg-acid2.gb"], 1);
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn cartridge() {
    let mut failed = screens(&["mbc3-tester/mbc3-tester.gb"], 2);
    for mbc in ["mbc1", "mbc2", "mbc5"] {
        failed.extend(registers(&format!(
            "mooneye-test-suite/emulator-only/{mbc}"
        )));
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn apu() {
    let roms = [
        "01-registers",
        "02-len ctr",
        "03-trigger",
        "04-sweep",
        "06-overflow on trigger",
        "07-len sweep period sync",
        "08-len ctr during power",
        "11-regs after power",
    ];
    let differs = |rom: &&&str| {
        let path = root().join(format!("blargg/dmg_sound/rom_singles/{rom}.gb"));
        let gb = run(&path, 30);
        (0xA000..0xA004)
            .map(|addr| gb.peek(addr))
            .ne([0x00, 0xDE, 0xB0, 0x61])
    };
    let failed: Vec<_> = roms.iter().filter(differs).collect();
    assert!(failed.is_empty(), "{failed:?}");
}
