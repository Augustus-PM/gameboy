# gameboy

Rust ile yazılmış Game Boy (DMG) emülatörü, Game Boy oyunları için küçük bir oyun motoru ve bu motorla yapılmış tek tuşlu oyun **Pırpır**.

- **Emülatör:** `core/` platformdan bağımsız çekirdek (`gb-core`), `desktop/` masaüstü uygulaması (`gb-desktop`), `android/` Android uygulaması. Tanımı (TODO) [PROJE.md](PROJE.md) dosyasındadır.
- **Oyun motoru:** `gb_engine/` (`gb-engine`). Oyun Rust'ta yazılır; program çalışınca her yöntem çağrısı ROM'a birkaç Game Boy opcode'u ekler. GBDK, RGBDS gibi araçlar gerekmez.
- **Pırpır:** `games/pirpir/`. Kuş A (X) ile zıplar; boruya ya da yere çarpınca oyun biter. Rekor, pilli kartuş RAM'inde (`pirpir.sav`) saklanır.

## Çalıştırma

```sh
cargo run -p pirpir                              # 32 KB'lık pirpir.gb dosyasını üretir
cargo run -p gb-desktop --release -- pirpir.gb   # oyunu masaüstünde açar
cargo test -p pirpir --release                   # oyunu emülatörde 60 saniye oynayan bot testi
cargo run -p gb-desktop --release -- farklı-game.gb # başka rom için
```

Linux'ta gereken paketler, emülatör testleri ve Android derlemesi için (TODO) [PROJE.md](PROJE.md) bölüm 9 ve 11'e bakın. Android uygulamasında `pirpir.gb`, ROM düğmesiyle seçilir.

ROM başlığında Nintendo logosu yoktur; bu yüzden gerçek Game Boy'da ve boot ROM çalıştıran emülatörlerde açılmaz.

## Klavye kontrol şeması

Köşeli ve yuvarlak parantez içindekiler klavye tuşu, altlarındaki Game Boy düğmesidir; `[^] [<] [>] [v]` ok tuşlarıdır.

```
+-------------------------------+
|  +-------------------------+  |
|  |                         |  |
|  |          ekran          |  |
|  |                         |  |
|  +-------------------------+  |
|                               |
|      [^]                      |
|   [<]   [>]        (Z)  (X)   |
|      [v]            B    A    |
|                               |
|    [Backspace]    [Enter]     |
|      SELECT        START      |
+-------------------------------+
```

| Klavye | Game Boy | Pırpır |
|---|---|---|
| Ok tuşları | Yön tuşları | – |
| X | A | Zıpla, oyunu başlat, yeniden oyna |
| Z | B | – |
| Enter | START | – |
| Backspace | SELECT | – |
| Esc | – | Çıkış; rekor `pirpir.sav` dosyasına yazılır |
