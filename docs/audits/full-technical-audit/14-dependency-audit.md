# 14 · Bağımlılık denetimi

**Puan: 64/100.** Bilinen açık yok, lisanslar izin verici. Grafik geniş, CI denetimi yok.

## 1. Yönetici özeti

- Kilit dosyasında 374 paket. Windows masaüstü normal grafiğinde 178, GPU'suz 106, FFI 62, metinsiz render 2.
- Bilinen güvenlik açığı yok. 5 bakımsız paket uyarısı var.
- Çıkarılması net kazançlı tek paket `rightkit-power`.

## 2. Mevcut durum

- Doğrudan bağımlılıklar amaca uygun: winit, wgpu, cosmic-text, accesskit, arboard, softbuffer.
- Lisanslar MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, CC0. `self_cell` seçenekli Apache/GPL.

## 3. İncelenen sistemler ve dosyalar

- `Cargo.toml`, `Cargo.lock`, `crates/*/Cargo.toml`

## 4. Test ve ölçüm yöntemi

- `cargo tree`, `cargo metadata`, `cargo audit` (veritabanı bu oturumda indirildi), `cargo bloat`.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Bağımlılık değerlendirmesi:

| Bağımlılık | Karar | Gerekçe |
|---|---|---|
| wgpu / naga | Koru | .text'in yaklaşık yarısı, ancak dört grafik API'sini yazmanın bakım maliyeti çok daha yüksek |
| cosmic-text | Koru | Şekillendirme, bidi, yedek font |
| winit, accesskit | Koru | Platform kapsamı |
| arboard, softbuffer | Koru | Küçük |
| rightkit-power | Değiştir | Birkaç olay için 24.600 satırlık geçişli crate ve 37 s derleme |
| pollster, bytemuck | Koru | Çok küçük |

Crate başına ikili payı:

```text

 File  .text     Size Crate
18.4%  24.7%   1.7MiB naga
11.5%  15.4%   1.1MiB wgpu_core
 8.3%  11.1% 795.2KiB wgpu_hal
 7.1%   9.5% 677.4KiB std
 4.2%   5.7% 403.5KiB harfrust
 2.9%   3.8% 273.7KiB skrifa
 2.5%   3.4% 243.2KiB read_fonts
 2.3%   3.1% 220.9KiB swash
 2.2%   3.0% 210.8KiB cosmic_text
 1.8%   2.4% 172.6KiB accesskit_windows
 1.6%   2.2% 156.2KiB winit
 1.6%   2.1% 152.3KiB accesskit_consumer
 0.9%   1.2%  85.5KiB ash
 0.8%   1.1%  75.8KiB zeno
 0.8%   1.1%  75.5KiB nativyra_render
 0.8%   1.1%  75.1KiB wgpu
 0.6%   0.8%  59.7KiB nativyra_ui
 0.5%   0.7%  46.7KiB glow
 0.4%   0.6%  40.6KiB wgpu_types
 0.4%   0.5%  36.1KiB softbuffer
 0.4%   0.5%  34.8KiB nativyra
 0.4%   0.5%  33.5KiB rightkit_power
 0.3%   0.4%  30.0KiB gpu_allocator
 0.3%   0.4%  25.0KiB fontdb
 0.2%   0.3%  22.4KiB hashbrown
 2.3%   3.1% 222.5KiB And 67 more crates. Use -n N to show more.
74.6% 100.0%   7.0MiB .text section size, the file size is 9.3MiB
```

Ham veri: [cargo-audit.txt](benchmark-data/raw/cargo-audit.txt), [bloat-crates.txt](benchmark-data/raw/bloat-crates.txt).

## 6. Güçlü yönler

- GPU ve metin özellik bayraklarıyla ayrılmış.
- wgpu varsayılan özellikleri kapalı.
- Platform bağımlılıkları hedefe göre koşullu.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [DEP-01](#dep-01) | P2 | Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok | Ölçülmüş |
| [DEP-02](#dep-02) | P3 | Yinelenen sürümler ve tanımsız en düşük Rust sürümü | Ölçülmüş |
| [BLD-01](13-build-time-and-disk-usage.md#bld-01) | P1 | `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor | Ölçülmüş |

<a id="dep-01"></a>
### DEP-01 · Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [.github/workflows/native.yml:45](../../../.github/workflows/native.yml#L45)
- **Açıklama:** `paste`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`. Bilinen güvenlik açığı bulunmadı.
- **Yeniden üretim:** `cargo audit` (374 crate).
- **Kanıt:** 0 güvenlik açığı, 5 uyarı (RUSTSEC-2024-0436, 2026-0192, 2026-0370, 2026-0371, 2026-0372).
- **Etkilenen:** `ttf-parser`: tümü. zbus ailesi: Linux

<a id="dep-02"></a>
### DEP-02 · Yinelenen sürümler ve tanımsız en düşük Rust sürümü

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [Cargo.toml:5](../../../Cargo.toml#L5)
- **Açıklama:** 30 crate adı birden çok sürümle geliyor (`windows` 0.58 ve 0.62, `windows-sys` ×4). `rust-version` alanı yok, belge güç olayları için 1.98 diyor.
- **Yeniden üretim:** `cargo tree -d`.
- **Kanıt:** 36 fazladan sürüm. Linux derlemesi 1.97.1 ile geçti.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **DEP-01:** Üst bağımlılıklar üzerinden geliyor. `zbus` ailesi yalnızca Linux.
- **DEP-02:** Üst crate'lerin farklı sürümleri.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **DEP-01:** CI'ya haftalık `cargo audit` veya `cargo deny`. Üst projeleri izle.
- **DEP-02:** `rust-version` ekle ve CI'da dene. Yinelenenleri üst sürüm geçişlerinde azalt.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **DEP-01:** Risk görünürlüğü.
- **DEP-02:** Tahmin: birkaç saniye derleme.

## 11. Uygulama zorluğu

- **DEP-01:** Düşük
- **DEP-02:** Düşük

## 12. Değişiklik riskleri

- **DEP-01:** Yanlış alarm CI'yı kırabilir, uyarı düzeyinde tut.
- **DEP-02:** Zorla birleştirme kırılma yaratır.

## 13. Önceliklendirilmiş öneriler

1. **P1** [BLD-01](13-build-time-and-disk-usage.md#bld-01): `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor
2. **P2** DEP-01: Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok
3. **P3** DEP-02: Yinelenen sürümler ve tanımsız en düşük Rust sürümü

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Tam lisans metni ve gömülü kaynak denetimi yapılmadı, yalnızca bildirilen ifadeler okundu.

## 15. Genel değerlendirme

Grafik geniş ama gerekçeli. Bir paketin değiştirilmesi ve CI'da denetim yeterli.
