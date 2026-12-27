# 12 · Rust performansı ve güvenliği

**Puan: 90/100.** `unsafe` yalnızca FFI sınırında, Miri'nin çalıştırabildiği testler temiz.

## 1. Yönetici özeti

- `unsafe` çalışma alanı genelinde yasak, yalnızca FFI sınırında açılıyor.
- Üç gerçek işaretçi işlemi var: `from_raw_parts` ve iki `copy_nonoverlapping`. Hepsi uzunluk ve null denetimli, güvenlik koşulu belgeli.
- Miri çalıştırabildiği bütün testlerde tanımsız davranış bulmadı.

## 2. Mevcut durum

- FFI işlevleri `catch_unwind` ile sarılı, bağlamlar iş parçacığına bağlı ve tutamaçlar kuşaklı.
- Dinamik dağıtım yalnızca uyandırma kancası ve sinyal kapanışlarında.

## 3. İncelenen sistemler ve dosyalar

- `crates/ffi/src/{lib,ui}.rs`, `crates/desktop/src/worker.rs`, `crates/render/src/gpu.rs` (atomikler)

## 4. Test ve ölçüm yöntemi

- Miri nightly, yalıtılmış araç zinciri: core, layout, render çekirdeği, ffi ve ui testleri tek tek.
- AddressSanitizer çalıştırılmadı: Miri işaretçi yolunu kapsadı, MSVC ASan kurulumu eklenmedi.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Miri sonucu:

- core 2/2, layout 4/4, render (metinsiz) 3/3, ffi 2/2 geçti.
- ui: 17 testten 12'si geçti. 4 test Miri'nin desteklemediği `GetUserPreferredUILanguages` çağrısında durdu, 1 test 80 s sınırını aştı. Bunlar hata değil, kapsam dışı.

Derleme profili etkisi (p50 oranı) `variant-*.csv` içinde: fat LTO çoğu ölçümde ±%5.

Ham veri: [miri.txt](benchmark-data/raw/miri.txt), [variant-tree-h.csv](benchmark-data/raw/variant-tree-h.csv), [variant-tree-ltofat.csv](benchmark-data/raw/variant-tree-ltofat.csv), [variant-tree-size.csv](benchmark-data/raw/variant-tree-size.csv).

## 6. Güçlü yönler

- Örnek alınacak kadar dar `unsafe` yüzeyi.
- Kilit sırası sorunu olabilecek yer yok, tek mutex/condvar kuyruğu testli.
- Klon maliyeti sıcak yolda yok, görüntüler `Arc`.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [RST-01](#rst-01) | P3 | Uygulama geri çağrısındaki panik süreci sonlandırıyor | Ölçülmüş |
| [RST-02](#rst-02) | P3 | FFI, panikten sonra bağlamı bozuk işaretlemiyor | Statik |
| [STB-01](15-stability-and-reliability.md#stb-01) | P3 | Pano hataları sessizce yutuluyor | Statik |
| [DEP-02](14-dependency-audit.md#dep-02) | P3 | Yinelenen sürümler ve tanımsız en düşük Rust sürümü | Ölçülmüş |

<a id="rst-01"></a>
### RST-01 · Uygulama geri çağrısındaki panik süreci sonlandırıyor

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:194](../../../crates/desktop/src/host.rs#L194)
- **Açıklama:** Panik yakalanmıyor, süreç 101 ile çıkıyor. Rust için kabul edilebilir varsayılan, ancak kayıt veya kurtarma kancası yok.
- **Yeniden üretim:** `app crash 1` ve bir tuş.
- **Kanıt:** Çıkış kodu 101, stderr'de panik iletisi. GUI alt sisteminde kullanıcı bir şey görmez.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="rst-02"></a>
### RST-02 · FFI, panikten sonra bağlamı bozuk işaretlemiyor

- **Önem:** P3 · **Tür:** Statik · **Güven:** Orta
- **Konum:** [crates/ffi/src/ui.rs:26](../../../crates/ffi/src/ui.rs#L26)
- **Açıklama:** `INTERNAL` dönen bağlam sonraki çağrılarda kullanılabiliyor.
- **Yeniden üretim:** Kod incelemesi. Fuzz'da panik tetiklenemedi.
- **Kanıt:** 120 tohum × 60 işlemde panik 0.
- **Etkilenen:** FFI istemcileri

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **RST-01:** Politika tanımlı değil.
- **RST-02:** Zehirlenme durumu tutulmuyor.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **RST-01:** Belgele, isteğe bağlı kapanış kancası ver.
- **RST-02:** Panik sonrası bağlamı kapat ve ayrı durum kodu ver.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **RST-01:** Tanılama.
- **RST-02:** Savunma derinliği.

## 11. Uygulama zorluğu

- **RST-01:** Düşük
- **RST-02:** Düşük

## 12. Değişiklik riskleri

- **RST-01:** Bozuk durumla devam etme riski, yakalama önerilmez.
- **RST-02:** ABI'ye durum kodu ekler.

## 13. Önceliklendirilmiş öneriler

1. **P3** RST-01: Uygulama geri çağrısındaki panik süreci sonlandırıyor
2. **P3** RST-02: FFI, panikten sonra bağlamı bozuk işaretlemiyor
3. **P3** [STB-01](15-stability-and-reliability.md#stb-01): Pano hataları sessizce yutuluyor
4. **P3** [DEP-02](14-dependency-audit.md#dep-02): Yinelenen sürümler ve tanımsız en düşük Rust sürümü

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- `nativyra_v1_ui_text`, `ui_read` ve `ui_paint` işaretçi yollarının Miri kapsamı kısmi. Python, C++ ve .NET testleri bunları gerçek DLL ile geçiyor.
- ThreadSanitizer Windows'ta yok.

## 15. Genel değerlendirme

Güvenlik açısından framework'ün en olgun yanı.
