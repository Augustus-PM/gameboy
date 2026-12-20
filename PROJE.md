# Game Boy Emülatörü (Rust)

Bu dosya projenin tek tanımıdır. Burada yazmayan özellik eklenmez; burada yazmayan bir ayrıntıda en az kod gerektiren çözüm seçilir.

## 1. Kapsam

**Yapılacak**

- Orijinal Game Boy (DMG) oyunlarını görüntü, ses, kontrol ve pil kaydıyla oynatan bir emülatör
- Kartuş türleri: düz ROM, MBC1, MBC2, MBC3 (saat dahil), MBC5
- Windows, Linux ve macOS için masaüstü uygulaması
- Aynı çekirdeği kullanan Android uygulaması (arm64-v8a, Android 11 ve üstü)

**Yapılmayacak**

- Game Boy Color, Super Game Boy, link kablosu, boot ROM
- Anlık durum kaydı (save state), hızlandırma, hata ayıklayıcı, menü, ayar dosyası, tuş atama, gamepad, shader

Depoya oyun ROM'u ya da Nintendo boot ROM'u konmaz.

## 2. Kod kuralları

### Hata denetimi

Hata yalnızca şu üç yerde ele alınır:

| Yer | Davranış |
|---|---|
| `GameBoy::new` | 32 KB'tan kısa dosyada ya da desteklenmeyen kartuş türünde `Err(&'static str)` |
| Masaüstü | Dosya, pencere ve ses işlemlerinde tek satırlık `expect("kısa mesaj")` |
| Android | `create` 0 dönerse tek bir `Toast`; köprüde `jni`'nin zorunlu kıldığı `?` dışında kontrol yoktur |

Bunun dışında hata kodu yazılmaz:

- Çekirdekte `unwrap`, `expect` ve `panic!` bulunmaz; `Result` yalnızca ROM açılışında kullanılır.
- Eşlenmemiş adres `0xFF` okunur, oraya yazma yok sayılır. Tanımsız opcode CPU'yu kilitler.
- Özel hata türü, `anyhow`, `thiserror`, `log`, yeniden deneme ve "olmaz ama olursa" denetimi eklenmez.

### Sadelik

- Kullanılmayan fonksiyon, parametre ve sabit bırakılmaz.
- Tek uygulaması olan trait, builder ve genel amaçlı yardımcı modül yazılmaz.
- Opcode'lar 512 ayrı kol olarak değil, bit alanlarıyla çözülür: `x = op >> 6`, `y = op >> 3 & 7`, `z = op & 7`.
- Komut süresi tablosu tutulmaz; süre, bellek erişimlerinden kendiliğinden çıkar (bölüm 6).
- `unsafe` yalnızca JNI köprüsünde kullanılır.
- Yorum yalnızca donanımın beklenmedik bir davranışını açıklar.
- Birim testi yazılmaz; doğrulama test ROM'larıyla yapılır (bölüm 9).
- `cargo fmt` varsayılan ayarla çalıştırılır ve derleyici uyarısı kalmaz.

## 3. Proje yapısı

Parantez içindeki sayı, `cargo fmt` sonrası en fazla satır sayısıdır.

```
gameboy/
├── Cargo.toml                    workspace: core, desktop, android/rust
├── .gitignore                    target/ test-roms/ *.gb *.sav jniLibs/ build/ .gradle/ local.properties
├── core/                         gb-core: platformdan bağımsız çekirdek, sıfır bağımlılık
│   ├── src/lib.rs          (80)  GameBoy, genel API, tuş sabitleri
│   ├── src/cpu.rs         (500)  SM83 komutları, kesmeler, HALT
│   ├── src/bus.rs         (150)  bellek haritası, tick, joypad, seri port, OAM DMA
│   ├── src/timer.rs        (90)  DIV, TIMA, TMA, TAC
│   ├── src/ppu.rs         (250)  LCD modları, satır çizimi, VBlank ve STAT
│   ├── src/apu.rs         (350)  dört ses kanalı, karıştırma, örnekleme
│   ├── src/cartridge.rs   (200)  başlık, MBC'ler, pil kaydı, saat
│   └── tests/roms.rs      (120)  test ROM'ları
├── desktop/src/main.rs    (120)  gb-desktop: pencere, klavye, ses, .sav
├── android/
│   ├── rust/src/lib.rs     (90)  gb-android: JNI köprüsü
│   ├── settings.gradle.kts
│   ├── gradlew, gradlew.bat, gradle/wrapper/
│   └── app/
│       ├── build.gradle.kts
│       └── src/main/
│           ├── AndroidManifest.xml
│           └── java/com/gb/emu/MainActivity.kt (220)
└── test-roms/                    indirilir, depoya girmez
```

Her crate'in kendi `Cargo.toml` dosyası vardır; ağaçta gösterilmedi.

Bağımlılık tek yönlüdür: `desktop` ve `android/rust`, `core`'u kullanır. `core` pencere, ses aygıtı, dosya ve iş parçacığı bilmez, `#[cfg(target_os)]` içermez; işletim sisteminden aldığı tek şey MBC3 saati için `SystemTime`'dır. Android'e taşınabilirliği sağlayan kural budur.

## 4. Sürümler

Sürümler 19 Aralık 2026'da kontrol edildi; Gradle ve NDK, bu Android eklentisinin varsayılanlarıdır. Kütüphanelerin arayüzü yakın zamanda değişti, bu yüzden eski örnekler yerine sağdaki notlara uyulur.

| Bileşen | Sürüm | Dikkat |
|---|---|---|
| Rust | güncel stable, edition 2024 | JNI fonksiyonlarında `#[unsafe(no_mangle)]` |
| `minifb` (masaüstü) | 0.29 | `WindowOptions`, `..WindowOptions::default()` ile biter |
| `cpal` (masaüstü) | 0.18 | Örnekleme hızı düz `u32`; `build_output_stream`, `StreamConfig`'i değer olarak alır |
| `jni` (Android) | 0.22 | Fonksiyonlar `JNIEnv` yerine `EnvUnowned` alır; gövde `with_env` kapanışında yazılır, `.resolve::<ThrowRuntimeExAndDefault>()` ile biter |
| `png` (yalnızca test) | 0.18 | `output_buffer_size()` artık `Option` döner |
| `cargo-ndk` | 4.1 | |
| Android Gradle Plugin | 9.5.3 | Kotlin desteği yerleşik; `org.jetbrains.kotlin.android` eklenirse derleme durur |
| Gradle / JDK | 9.6.0 / 17 | |
| NDK | 28.2.13676358 | 16 KB sayfa hizalaması r28 ile kendiliğinden gelir |

Tabloda olmayan bağımlılık eklenmez.

## 5. Çekirdek API'si

```rust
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

impl GameBoy {
    /// `save`: önceki `save_data` çıktısı, yoksa boş dilim.
    pub fn new(rom: Vec<u8>, save: &[u8], sample_rate: u32) -> Result<Self, &'static str>;
    /// Bir kare süresi (70 224 T-cycle) çalıştırır.
    pub fn run_frame(&mut self, buttons: u8);
    /// Son tamamlanan kare: 160×144, 0xFFRRGGBB.
    pub fn frame(&self) -> &[u32];
    /// Son çağrıdan beri üretilen ses: sol, sağ, sol, sağ…
    pub fn take_audio(&mut self) -> Vec<i16>;
    /// Pilli kartuşun kaydı; pil yoksa boş.
    pub fn save_data(&self) -> Vec<u8>;
    /// Testler için: saati ilerletmeden bellek okur.
    pub fn peek(&self, addr: u16) -> u8;
    /// Testler için: B, C, D, E, H, L.
    pub fn registers(&self) -> &[u8];
}
```

Dört ton `0xFFFFFFFF`, `0xFFAAAAAA`, `0xFF555555`, `0xFF000000`'dır; test görüntüleri bunları bekler. Bu piksel biçimi hem `minifb`'ye hem Android `Bitmap.setPixels`'e dönüştürülmeden verilir.

## 6. Donanım: sık hata yapılan noktalar

Adresler, yazmaç değerleri ve kartuş türleri onaltılık, diğer sayılar onluktur. Burada olmayan ayrıntı için Pan Docs'a bakılır.

**Zamanlama**

- Saat 4 194 304 Hz, 1 M-cycle = 4 T-cycle.
- `Bus::read` ve `Bus::write` önce `tick()` çağırır, sonra erişir. CPU'nun iç beklemeleri de birer `tick()`'tir. `tick()` timer, PPU, APU ve seri portu 1 M-cycle ilerletir.
- `run_frame` sabit süre çalışır, VBlank beklemez: LCD kapalıyken VBlank hiç gelmez. Fazladan çalışan M-cycle'lar sonraki kareden düşülür.

**CPU**

- Boot sonrası: AF=01B0 BC=0013 DE=00D8 HL=014D SP=FFFE PC=0100, 16 bitlik DIV sayacı ABCC, LCDC=91, BGP=FC, IF=E1, NR50=77, NR51=F3, ses açık.
- F'nin alt 4 biti her zaman 0'dır, `POP AF` sonrasında da.
- `EI` kendisinden sonraki komuttan sonra etkili olur, `DI` hemen.
- Kesme, sıradaki opcode okunurken denetlenir; kesmeye geçiş bu okuma dahil 5 M-cycle sürer. HALT'ta da her M-cycle aynı okuma yapılıp atılır. En düşük bit önceliklidir, adres 0x40 + 8 × bit.
- `IE & IF` sıfırdan farklı olunca HALT, IME=0 olsa bile biter. IME=0 iken ve kesme zaten bekliyorken çalışan HALT durmaz; sonraki bayt iki kez okunur.
- `RLCA`, `RRCA`, `RLA`, `RRA` Z'yi sıfırlar. `ADD SP,e` ve `LD HL,SP+e` H ile C'yi alt baytın işaretsiz toplamından hesaplar.

**Timer**

- TIMA, "TAC etkin VE seçili DIV biti" ifadesi 1'den 0'a düşünce artar (TAC 00→bit 9, 01→3, 10→5, 11→7). DIV'e ve TAC'a yazmak da bu düşüşü üretebilir.
- Taşan TIMA 1 M-cycle 0 kalır, sonra TMA yüklenir ve kesme istenir. Arada TIMA'ya yazmak yüklemeyi iptal eder. Yükleme anında TIMA'ya yazma yok sayılır, TMA'ya yazma TIMA'ya da geçer.

**PPU**

- Satır 456 dot: 0–79 mod 2, 80–251 mod 3, 252–455 mod 0. 144–153. satırlar mod 1.
- Satır, mod 0'a girerken tek seferde çizilir; piksel FIFO'su yazılmaz. VBlank'te arka tampon görünen kareye kopyalanır.
- STAT kesmesi, etkin kaynakların (LY=LYC, mod 2, mod 1, mod 0) VEYA'sı 0'dan 1'e çıkınca istenir.
- Pencerenin kendi satır sayacı vardır ve yalnızca pencerenin çizildiği satırlarda artar. Pencere, karede WY=LY bir kez sağlandıktan sonra çizilir.
- Satır başına OAM sırasıyla ilk 10 sprite seçilir; seçim yalnızca Y'ye bakar. X'i küçük olan, eşitlikte OAM'de önce gelen üsttedir.
- Arka planın arkasında kalan sprite pikseli, altındaki sprite'ı yine de örter.
- 8×16 sprite'ta tile numarasının 0. biti yok sayılır.
- LCDC bit 0 kapalıysa arka plan ve pencere yerine BGP'nin 0. rengi çizilir; sprite'lar çizilmeye devam eder.
- LCD kapatılınca LY, mod ve pencere sayacı sıfırlanır, ekran beyaz olur.
- VRAM ve OAM erişim kilidi taklit edilmez. OAM DMA 160 baytı tek seferde kopyalar.

**APU**

- 512 Hz sıralayıcı, 16 bitlik DIV sayacının 12. bitinin düşen kenarıyla ilerler: 0, 2, 4, 6. adımlarda uzunluk; 2 ve 6'da sweep; 7'de zarf.
- DAC kapalıysa kanal kapanır ve tetikleme onu açamaz (NRx2 & 0xF8 = 0; kanal 3'te NR30 bit 7 = 0).
- NRx4'ün uzunluk biti, sıradaki adım uzunluk adımı değilken 0'dan 1'e geçerse sayaç hemen bir azalır. Tetikleme, 0 olan sayacı 64'e (kanal 3'te 256) kurar; aynı durumda bir eksiğine.
- NR52 ile kapatınca ses yazmaçları sıfırlanır ve yazmaya kapanır; uzunluk sayaçları ve dalga RAM'i korunur, uzunluklar yazılabilir. Açılınca sıralayıcı 0. adımdan başlar.
- NR10'dan NR52'ye okuma maskeleri: `80 3F 00 FF BF | FF 3F 00 FF BF | 7F FF 9F FF BF | FF FF 00 00 BF | 00 00 70`.
- Her M-cycle'ın karışımı toplanır, örnek başına ortalaması alınır, sonra DC süzülür: `y = x - cap; cap = x - y * 0.996`.

**Kartuş**

- Tür 0147'de, RAM boyu 0149'dadır. Banka adresi ROM ya da RAM boyuna göre modlanır.
- Pilli türler: 03, 06, 09, 0F, 10, 13, 1B, 1E.
- MBC1: 5 bitlik bankaya yazılan 0, 1 olur. 2 bitlik üst kısım mod 1'de 0000–3FFF bölgesini ve RAM bankasını da seçer.
- MBC2: 0000–3FFF yazmalarında adresin 8. biti 0 ise RAM izni, 1 ise banka seçimidir. RAM 512 × 4 bittir, üst 4 bit 1 okunur.
- MBC3: 8 bitlik bankaya yazılan 0, 1 olur. 4000–5FFF'e 08–0C yazılınca RAM yerine saat yazmaçları görünür; 6000–7FFF'e yazmak o anki saati bu yazmaçlara kopyalar. Saat, bir başlangıç anı ile `SystemTime` farkından hesaplanır; başlangıç anı `.sav` sonuna 8 bayt eklenir. Saati durdurma biti taklit edilmez.
- MBC5: banka 9 bittir ve 0 geçerlidir.

**Joypad ve seri port**

- FF00'da 0 "basılı" demektir. Bit 4 = 0 yönleri, bit 5 = 0 tuşları seçer. Yeni basışta joypad kesmesi istenir.
- Link kablosu yoktur: FF02'ye 81 yazılınca 1024 M-cycle sonra FF01 = FF olur ve seri kesmesi istenir.

## 7. Masaüstü

`gb-desktop <oyun.gb>` ile açılır. Kayıt aynı klasördeki `<oyun>.sav` dosyasıdır, kapanışta yazılır.

| Klavye | Game Boy |
|---|---|
| Ok tuşları | Yönler |
| X / Z | A / B |
| Enter / Backspace | Start / Select |
| Esc | Çıkış |

- Pencere 4 kat boyutta açılır ve en-boy oranını koruyarak büyür (`Scale::X4`, `ScaleMode::AspectRatioStretch`).
- Ses `f32` çıkış akışıdır; ana döngüyle arasında `Arc<Mutex<VecDeque<i16>>>` kuyruğu vardır. Akış `BufferSize::Fixed(1024)` ile açılır, çünkü varsayılan tampon bazı Linux kurulumlarında bir saniyeyi aşar ve oyun takılır.
- Hızı ses belirler: `set_target_fps(0)` verilir; her kareden sonra kuyruk 60 ms'nin altına inene kadar 1 ms'lik uykularla beklenir. Ses aygıtı durursa pencere donmasın diye bekleme en çok 20 ms sürer.

## 8. Android

### JNI köprüsü

`crate-type = ["cdylib"]`, kütüphane adı `gb_android`. Kotlin tarafındaki karşılığı:

```kotlin
object Core {
    init { System.loadLibrary("gb_android") }

    external fun create(rom: ByteArray, save: ByteArray, sampleRate: Int): Long // geçersiz ROM'da 0
    external fun runFrame(handle: Long, buttons: Int, pixels: IntArray, audio: ShortArray): Int // ses örneği sayısı
    external fun saveData(handle: Long): ByteArray
    external fun destroy(handle: Long)
}
```

Rust adları `Java_com_gb_emu_Core_create` biçimindedir, ikinci parametre `JObject`'tir. `handle`, `Box::into_raw` ile alınan `GameBoy` işaretçisidir.

### MainActivity.kt

Tek dosyada `Core`, `MainActivity` ve `ScreenView` bulunur. AndroidX, Compose ve XML yerleşimi kullanılmaz.

- Oyun `ACTION_OPEN_DOCUMENT` ile seçilir, depolama izni istenmez. Kayıt `filesDir/<ROM'un CRC32'si>.sav` dosyasıdır.
- Emülasyon kendi iş parçacığında çalışır: `onResume`'da başlar, `onPause`'da `join` ile durur. Kayıt, durduktan sonra `onPause`'da yazılır.
- Döngü: `runFrame` → `postInvalidate` → bloklayan `AudioTrack.write`. Hızı ses belirler, bu yüzden 120 Hz ekranda oyun hızlanmaz.
- `AudioTrack`: 48 000 Hz, stereo, 16 bit PCM, 60 ms tampon (`getMinBufferSize` daha büyükse o).
- Çizim: `Bitmap.setPixels`, tam sayı ölçek, filtre kapalı. Görüntü üstte (kamera deliği için %8 boşlukla), yön tuşları solda, A ve B sağda, SELECT, START ve ROM düğmesi altta.
- `onTouchEvent` her olayda tuş maskesini ekrandaki tüm parmaklardan yeniden hesaplar; yön ile A aynı anda basılabilmelidir.
- Sistem çubukları `insetsController` ile gizlenir, `keepScreenOn` açıktır.
- Manifest: `screenOrientation="portrait"`, tema `@android:style/Theme.DeviceDefault.NoActionBar`. Ekran yeniden oluşturulup oyun kaybolmasın diye `configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|uiMode|density"`.

### Gradle

`android/settings.gradle.kts`

```kotlin
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "gameboy"
include(":app")
```

`android/app/build.gradle.kts`

```kotlin
plugins { id("com.android.application") version "9.5.3" }

android {
    namespace = "com.gb.emu"
    compileSdk = 36
    defaultConfig {
        applicationId = "com.gb.emu"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "1.0"
    }
}
```

## 9. Testler

`core/tests/roms.rs`, aşağıdaki paketin `test-roms/` klasörüne açıldığını varsayar:
<https://github.com/c-sp/game-boy-test-roms/releases/download/v7.0/game-boy-test-roms-v7.0.zip>

| Test | ROM'lar | Yöntem (emüle edilen süre) |
|---|---|---|
| `cpu` | `blargg/cpu_instrs/cpu_instrs.gb` | ekran (55 sn) |
| `timing` | `blargg/` altında `instr_timing/instr_timing.gb`, `mem_timing/mem_timing.gb`, `mem_timing-2/mem_timing.gb`, `halt_bug.gb` | ekran (5 sn) |
| | `mooneye-test-suite/acceptance/timer/*` | yazmaç (10 sn) |
| `ppu` | `dmg-acid2/dmg-acid2.gb` | ekran (1 sn) |
| `cartridge` | `mooneye-test-suite/emulator-only/{mbc1,mbc2,mbc5}/*` | yazmaç (10 sn) |
| | `mbc3-tester/mbc3-tester.gb` | ekran (2 sn) |
| `apu` | `blargg/dmg_sound/rom_singles/` içinden 01, 02, 03, 04, 06, 07, 08, 11 | bellek (30 sn) |

- **Ekran:** `frame()`, ROM'un yanındaki beklenen PNG ile piksel piksel aynı olmalıdır (`*-dmg.png`, yoksa `*-dmg-cgb.png`). PNG'lerin kimi gri, kimi RGB, kimi RGBA'dır; `normalize_to_color8()` sonrası ilk kanal karşılaştırılır.
- **Yazmaç:** `registers() == [3, 5, 8, 13, 21, 34]`.
- **Bellek:** `peek` ile okunan 0xA000–0xA003 = `00 DE B0 61`.

Kapsam dışı kalan ROM'lar: `mbc1/multicart_rom_8Mb.gb` ve `dmg_sound` 05, 09, 10, 12. Bunların dışında atlama listesi genişletilmez, beklenen sonuç değiştirilmez.

Elle deneme için ücretsiz bir oyun: <https://github.com/pinobatch/libbet/releases/download/v0.08/libbet.gb>

## 10. Aşamalar

| # | İş | Bitti sayılması için |
|---|---|---|
| 1 | Çekirdek (ses hariç) | `cpu`, `timing`, `ppu`, `cartridge` geçer |
| 2 | APU | `apu` geçer |
| 3 | Masaüstü | Oyun açılır; görüntü, ses, tuşlar ve `.sav` çalışır |
| 4 | Android | `cargo check -p gb-android` uyarısız biter, APK telefonda açılır ve aynı oyun çalışır |

İlk üç aşama Android araçları olmadan tamamlanır.

## 11. Komutlar

```sh
# Linux'ta bir kez (Windows ve macOS'ta ek paket gerekmez)
sudo apt install libasound2-dev libxkbcommon-dev libwayland-dev

# Test ve çalıştırma (her zaman --release)
cargo test -p gb-core --release
cargo run -p gb-desktop --release -- oyun.gb

# Android hazırlığı, bir kez (ANDROID_HOME tanımlı olmalı)
sdkmanager "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"
rustup target add aarch64-linux-android
cargo install cargo-ndk
cd android && gradle wrapper --gradle-version 9.6.0 && cd ..   # aşağıdaki nota bak

# Android derleme ve kurulum
cargo ndk -t arm64-v8a -P 30 -o android/app/src/main/jniLibs build --release -p gb-android
cd android && ./gradlew assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

`gradle wrapper`, `settings.gradle.kts` varken ama `app/build.gradle.kts` yazılmadan önce çalıştırılır. Sonraya kalırsa, bilgisayardaki Gradle 9.6.0'dan eski olduğunda komut hata verir.

## 12. Teslim koşulları

- Bölüm 9'daki testlerin tamamı geçer.
- `cargo build --release --workspace` uyarısız biter.
- Dosyalar bölüm 3'teki yapıda ve satır sınırlarının içindedir.
- `todo!()`, TODO yorumu, boş gövde ya da sahte veri kalmamıştır.

## Kaynaklar

- Donanım başvurusu: <https://gbdev.io/pandocs/>
- Test ROM'ları: <https://github.com/c-sp/game-boy-test-roms>
- Android Gradle Plugin 9.5: <https://developer.android.com/build/releases/agp-9-5-0-release-notes>
- Yerleşik Kotlin: <https://developer.android.com/build/migrate-to-built-in-kotlin>
