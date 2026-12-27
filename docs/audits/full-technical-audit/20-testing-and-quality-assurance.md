# 20 · Test ve kalite güvencesi

**Puan: 60/100.** Testler anlamlı, en riskli katmanlar kapsam dışında.

## 1. Yönetici özeti

- 40 otomatik test geçti, 3 donanım testi elle çalıştırılıp geçti.
- Testler davranışa odaklı ve deterministik. Bölge kapsaması %68.
- En riskli dosyalar en düşük kapsamda: `host.rs` %9,5, `gpu.rs` %16, `ffi/ui.rs` %22.

## 2. Mevcut durum

- CI: üç işletim sisteminde fmt, clippy, test, C/C++/Python/.NET istemcileri. GPU, ARM64, görsel, fuzz, kapsama ve bağımlılık denetimi yok.

## 3. İncelenen sistemler ve dosyalar

- `crates/*/src` test modülleri, `tests/`, `.github/workflows/native.yml`

## 4. Test ve ölçüm yöntemi

- `cargo test --workspace --all-targets --all-features`, `cargo llvm-cov`, Linux'ta aynı küme, yerel UIA betikleri.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Dosya | Bölge kapsaması |
|---|---:|
| core/lib.rs | %97,7 |
| layout/lib.rs | %97,9 |
| render/lib.rs | %97,0 |
| render/text.rs | %91,0 |
| render/gpu.rs | %16,2 |
| ui/lib.rs | %94,0 |
| ui/edit.rs | %73,2 |
| ui/paint.rs | %80,6 |
| desktop/worker.rs | %95,3 |
| desktop/host.rs | %9,5 |
| ffi/ui.rs | %22,3 |
| **Toplam** | **%68,0** |

Donanım, UIA ve dil bağı testleri bu yüzdelere dahil değildir, gerçek kapsama daha yüksektir.

Ham veri: [cargo-test.txt](benchmark-data/raw/cargo-test.txt), [coverage.txt](benchmark-data/raw/coverage.txt), [linux-wsl.txt](benchmark-data/raw/linux-wsl.txt), [project-native-tests.txt](benchmark-data/raw/project-native-tests.txt).

## 6. Güçlü yönler

- CPU ve GPU piksel karşılaştırması, artımlı ve tam boyama karşılaştırması gibi güçlü test türleri var.
- Beklentiler ölçülmemiş şeyi gizlemiyor, `ignore` nedenleri yazılı.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [TST-01](#tst-01) | P2 | En riskli kod en az test edilen kod | Ölçülmüş |
| [TST-02](#tst-02) | P2 | Görsel gerileme, fuzz ve benchmark kapısı yok | Statik |
| [DEP-01](14-dependency-audit.md#dep-01) | P2 | Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok | Ölçülmüş |
| [REN-01](05-rendering-architecture.md#ren-01) | P2 | `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor | Ölçülmüş |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |

<a id="tst-01"></a>
### TST-01 · En riskli kod en az test edilen kod

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:639](../../../crates/desktop/src/host.rs#L639), [crates/render/src/gpu.rs:659](../../../crates/render/src/gpu.rs#L659)
- **Açıklama:** Host, GPU ve FFI UI katmanlarının otomatik kapsaması düşük. Bu denetimin önemli bulguları bu katmanlarda veya önbellek sınırlarında çıktı.
- **Yeniden üretim:** `cargo llvm-cov` (bölge kapsaması).
- **Kanıt:** Toplam %68. `host.rs` %9,5, `gpu.rs` %16,2, `ffi/ui.rs` %22,3. Diğer çekirdek dosyalar %73–100.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="tst-02"></a>
### TST-02 · Görsel gerileme, fuzz ve benchmark kapısı yok

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [.github/workflows/native.yml:46](../../../.github/workflows/native.yml#L46)
- **Açıklama:** Artımlı ile tam boyama tek senaryoda test ediliyor. Rastgele işlem dizisi REN-01'i hemen buldu.
- **Yeniden üretim:** harness `probe` 120 tohum.
- **Kanıt:** 13 uyuşmazlık / 7.200 kare.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **TST-01:** GPU ve pencere testleri elle ve `ignore` işaretli.
- **TST-02:** Altyapı kurulmamış.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **TST-01:** WARP/llvmpipe ile CI GPU testi, atlas sınırı ve önbellek taşma testleri, FFI testleri Rust içinde.
- **TST-02:** `probe` benzeri özellik testini depoya al. Eşikli mikro benchmark'ı elle iş akışına koy.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **TST-01:** Gerileme yakalama.
- **TST-02:** Gerileme yakalama.

## 11. Uygulama zorluğu

- **TST-01:** Orta
- **TST-02:** Düşük

## 12. Değişiklik riskleri

- **TST-01:** Yazılım sürücüsü farkları.
- **TST-02:** Paylaşılan CI makinesinde zamanlama gürültüsü.

## 13. Önceliklendirilmiş öneriler

1. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
2. **P2** TST-01: En riskli kod en az test edilen kod
3. **P2** TST-02: Görsel gerileme, fuzz ve benchmark kapısı yok
4. **P2** [DEP-01](14-dependency-audit.md#dep-01): Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok
5. **P2** [REN-01](05-rendering-architecture.md#ren-01): `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Testlerin tekrar kararlılığı uzun döngüde ölçülmedi. Proje belleği bir kez görülen Lines odak zaman aşımını kaydediyor.

## 15. Genel değerlendirme

Küçük ekip için iyi düzey. Bu denetimin bulduğu hataların çoğu, önbellek sınırı ve rastgele işlem testleriyle yakalanırdı.
