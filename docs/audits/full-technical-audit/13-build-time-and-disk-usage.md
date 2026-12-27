# 13 · Derleme süresi ve disk

**Puan: 60/100.** Artımlı derleme 4–5 s. Tek bir bağımlılık temiz derlemeyi %39 uzatıyor.

## 1. Yönetici özeti

- Artımlı debug 4,0–4,7 s, artımlı kontrol 1,0 s, artımlı sürüm (GPU'suz) 3,6–3,8 s.
- Temiz sürüm 93 s (sıcak dosya önbelleği), `rightkit-power` olmadan 56 s.
- İkili 9,8 MB, bunun .text bölümünün yaklaşık yarısı wgpu ve naga.

## 2. Mevcut durum

- 197 derleme birimi. Özel sürüm profili ve bağlayıcı ayarı yok.
- Uygulamanın ve framework'ün kendi kodu .text'in yaklaşık %2,4'ü.

## 3. İncelenen sistemler ve dosyalar

- `Cargo.toml`, `crates/desktop/Cargo.toml`, `crates/render/Cargo.toml`

## 4. Test ve ölçüm yöntemi

- Depo kopyasında ardışık temiz derlemeler, 12 iş parçacığı, çevrimdışı.
- Artımlı: her crate'e gerçek yeni işlev eklenerek 3 tekrar.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Temiz derleme varyantları (ms, çıkış, hedef MB, ikili bayt):

```text
release_clean_repeat,93161,0,1150,9766400
release_clean_no_rightkit_repeat,56409,0,815,9692160
release_clean_no_gpu,77701,0,711,3529216
```

Artımlı (ms):

```text
warm_debug,68422,0
inc_debug_core,4642,0
inc_debug_core,4422,0
inc_debug_core,4558,0
inc_debug_render,4366,0
inc_debug_render,4336,0
inc_debug_render,4328,0
inc_debug_ui,3983,0
inc_debug_ui,3982,0
inc_debug_ui,3964,0
inc_debug_desktop,4687,0
inc_debug_desktop,5420,0
inc_debug_desktop,4573,0
inc_debug_example,4062,0
warm_check,52177,0
inc_check_ui,1030,0
inc_release_ui,3813,0
inc_release_ui,3617,0
inc_release_render,3696,0
inc_release_render,3831,0
```

Profil varyantları (iki örnek ve FFI, eşzamanlı derlendi):

```text
ltofat,239s,calc=8561152,ffi=2246656,rc=0
size,209s,calc=5141504,ffi=1800704,rc=0
```

Ham veri: [build-times.csv](benchmark-data/raw/build-times.csv), [build-variants.csv](benchmark-data/raw/build-variants.csv), [incremental.csv](benchmark-data/raw/incremental.csv), [profile-variants.csv](benchmark-data/raw/profile-variants.csv), [bloat-crates.txt](benchmark-data/raw/bloat-crates.txt).

## 6. Güçlü yönler

- Framework crate'leri küçük, değişiklik döngüsü hızlı.
- Neredeyse hiç kendi proc macro'su yok.
- GPU'suz ikili 3,5 MB.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [BLD-01](#bld-01) | P1 | `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor | Ölçülmüş |
| [BLD-02](#bld-02) | P3 | Dağıtım için sürüm profili yok | Ölçülmüş |
| [BLD-03](#bld-03) | P4 | Yerel `target/` 8,1 GB | Ölçülmüş |
| [DEP-02](14-dependency-audit.md#dep-02) | P3 | Yinelenen sürümler ve tanımsız en düşük Rust sürümü | Ölçülmüş |

<a id="bld-01"></a>
### BLD-01 · `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor

- **Önem:** P1 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/desktop/Cargo.toml:29](../../../crates/desktop/Cargo.toml#L29), [crates/desktop/src/host.rs:581](../../../crates/desktop/src/host.rs#L581)
- **Açıklama:** Yalnızca uykudan dönüş ve oturum sonu olayı için kullanılan bağımlılık, `rightkit-child-process` üzerinden `windows` crate'inde yaklaşık yüz özellik açıyor.
- **Yeniden üretim:** Kopyada bağımlılığı çıkarıp temiz derle (`raw/build-variants.csv`).
- **Kanıt:** Aynı koşullarda ardışık: 93,2 s → 56,4 s (ilk tekrar 57,3 s). Hedef dizin 1.150 → 815 MB. İkili 9,77 → 9,69 MB. İlk soğuk ölçüm 134 s idi, karşılaştırmada kullanılmadı.
- **Etkilenen:** Windows, macOS

<a id="bld-02"></a>
### BLD-02 · Dağıtım için sürüm profili yok

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [Cargo.toml:17](../../../Cargo.toml#L17)
- **Açıklama:** LTO, codegen birimi ve panic ayarı varsayılan.
- **Yeniden üretim:** `raw/profile-variants.csv`, `variant-*.csv`.
- **Kanıt:** Fat LTO + CGU=1: 9,77 → 8,56 MB, çoğu mikro ölçümde ±%5. `opt-level=s` + abort: 5,14 MB, CPU form boyaması %23–33, temizleme 2–4 kat yavaş. İkisi eşzamanlı derlendi, süre 209–239 s.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="bld-03"></a>
### BLD-03 · Yerel `target/` 8,1 GB

- **Önem:** P4 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [Cargo.toml:18](../../../Cargo.toml#L18)
- **Açıklama:** Debug 6,0 GB, sürüm 1,6 GB, GPU'suz 0,375 GB.
- **Yeniden üretim:** `du`.
- **Kanıt:** Temiz sürüm derlemesi 1,15 GB, yani fazlası birikim.
- **Etkilenen:** Geliştirici makineleri

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **BLD-01:** Geçişli özellik birleşimi. Ayrıca ek bir iş parçacığı ve gizli pencere.
- **BLD-02:** Profil tanımlanmamış.
- **BLD-03:** Birden çok özellik kümesi ve artımlı önbellek birikimi.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **BLD-01:** winit mesaj kancası veya küçük bir platform modülü ile `WM_POWERBROADCAST` dinle.
- **BLD-02:** Ayrı `dist` profili: fat LTO, CGU=1. Boyut hedefi varsa yalnızca bağımlılıkları `s` ile derle.
- **BLD-03:** Dönemsel temizlik, bağımlılıklar için `debug=0`.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **BLD-01:** Ölçülmüş: temiz sürüm derlemesinde 36,8 s (%39), 335 MB.
- **BLD-02:** Ölçülmüş: %12 küçülme. Hız kazancı anlamlı değil.
- **BLD-03:** Tahmin: birkaç GB.

## 11. Uygulama zorluğu

- **BLD-01:** Düşük
- **BLD-02:** Düşük
- **BLD-03:** Düşük

## 12. Değişiklik riskleri

- **BLD-01:** Uyku dönüşünde yüzey yenileme yeniden test edilmeli. `unsafe` yasağı ayrı küçük crate gerektirebilir.
- **BLD-02:** Derleme süresi artar. `panic=abort` FFI `catch_unwind` korumasını kaldırır.
- **BLD-03:** Bağımlılıklarda hata ayıklama bilgisi kaybı.

## 13. Önceliklendirilmiş öneriler

1. **P1** BLD-01: `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor
2. **P3** BLD-02: Dağıtım için sürüm profili yok
3. **P3** [DEP-02](14-dependency-audit.md#dep-02): Yinelenen sürümler ve tanımsız en düşük Rust sürümü
4. **P4** BLD-03: Yerel `target/` 8,1 GB

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Farklı bağlayıcı (lld) denenmedi.
- macOS derleme süresi. Linux (WSL, 1.97.1) sürüm derlemesi 105–143 s.

## 15. Genel değerlendirme

BLD-01 tüm denetimin en iyi kazanç/emek oranına sahip önerisi.
