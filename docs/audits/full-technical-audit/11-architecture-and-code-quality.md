# 11 · Mimari ve kod kalitesi

**Puan: 72/100.** Katmanlar temiz ve küçük. Düz veri yapısı ve metin türünde hatalar sınır koyuyor.

## 1. Yönetici özeti

- Yaklaşık 6.160 satır, 6 crate, döngüsüz bağımlılık: core → layout / render → ui → desktop / ffi.
- Kod okunabilir, yorumlar nedenleri anlatıyor, ölü kod veya sahte uygulama bulunmadı.
- Büyümeyi sınırlayan üç şey: düz ağaç, metin türünde hata, elle bağlanan yerleşim.

## 2. Mevcut durum

- Satırlar: ui 2.796, render 1.499, desktop 994, ffi 457, layout 275, core 141.
- `Ui` tek büyük tür (durum, girdi, anlam, sahne), ancak dosyalara bölünmüş. Şimdilik sorun değil, büyürse tanrı nesneye dönüşür.

## 3. İncelenen sistemler ve dosyalar

- Bütün `crates/*/src`, `ARCHITECTURE.md`, `Cargo.toml`

## 4. Test ve ölçüm yöntemi

- Kaynağın tamamı okundu.
- Clippy `-D warnings` ve pedantic özet.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Clippy (varsayılan, tüm hedef ve özellikler) 0 uyarı. Pedantic özeti: 60 `must_use` adayı, 38 paniğe açık indeksleme, 33 `unwrap`. Bunlar kusur listesi değil, okuma ipucu.

Ham veri: [clippy-pedantic.txt](benchmark-data/raw/clippy-pedantic.txt).

## 6. Güçlü yönler

- Render crate'i UI olmadan, UI crate'i pencere olmadan derleniyor ve test ediliyor.
- GPU tamamen isteğe bağlı özellik.
- Kimlikler süreç genelinde tekil, bayat kimlik reddediliyor.
- Belgeler ölçülmemiş şeyi ölçülmüş gibi sunmuyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [ARC-01](#arc-01) | P2 | Ağaç, düz harita ve sıra vektörüyle temsil ediliyor | Statik |
| [ARC-02](#arc-02) | P2 | Render hataları metin türünde | Statik |
| [ARC-03](#arc-03) | P3 | ADR ve uygulama özelliğinde büyüme sınırı yok | Statik |
| [LAY-01](06-layout-and-components.md#lay-01) | P1 | Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | Statik |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |

<a id="arc-01"></a>
### ARC-01 · Ağaç, düz harita ve sıra vektörüyle temsil ediliyor

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:154](../../../crates/ui/src/lib.rs#L154)
- **Açıklama:** Ebeveyn bilgisi var, çocuk listesi yok. Tekrarlanan tam taramaların ortak kökü bu.
- **Yeniden üretim:** Kod incelemesi, `headless tree`.
- **Kanıt:** CPU-03, CPU-05, LAY-02, LAY-03 ve ACC-01 eğrileri.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="arc-02"></a>
### ARC-02 · Render hataları metin türünde

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:130](../../../crates/render/src/gpu.rs#L130)
- **Açıklama:** Çağıran hatanın türünü ayıramıyor.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** GPU-02 davranışı.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="arc-03"></a>
### ARC-03 · ADR ve uygulama özelliğinde büyüme sınırı yok

- **Önem:** P3 · **Tür:** Statik · **Güven:** Orta
- **Konum:** [crates/desktop/src/lib.rs:13](../../../crates/desktop/src/lib.rs#L13)
- **Açıklama:** `Application` 16 metoda ulaştı (3 zorunlu). Mimari kararlar tek belgede dağınık, `docs/adr/` yok.
- **Yeniden üretim:** Kod ve belge incelemesi.
- **Kanıt:** Metot listesi.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **ARC-01:** Basitlik lehine erken seçim. 1–2 bin kontrole kadar doğru bir seçim.
- **ARC-02:** `Result<T, String>`.
- **ARC-03:** Her host olayı ayrı metot.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **ARC-01:** Kuşaklı dizin (arena) ve çocuk bağlantıları.
- **ARC-02:** `enum PresentError`.
- **ARC-03:** Olayları tek `Event` türünde grupla. Önemli kararları ADR olarak yaz.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **ARC-01:** Bağlı bulgularda sayılır, ayrıca toplanmaz.
- **ARC-02:** GPU-02'nin ön koşulu.
- **ARC-03:** Bakım kolaylığı.

## 11. Uygulama zorluğu

- **ARC-01:** Yüksek
- **ARC-02:** Düşük
- **ARC-03:** Orta

## 12. Değişiklik riskleri

- **ARC-01:** Çekirdek veri yapısı değişikliği.
- **ARC-02:** Public API kırılır, sürüm öncesi uygun.
- **ARC-03:** API kırar.

## 13. Önceliklendirilmiş öneriler

1. **P1** [LAY-01](06-layout-and-components.md#lay-01): Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor
2. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
3. **P2** ARC-01: Ağaç, düz harita ve sıra vektörüyle temsil ediliyor
4. **P2** ARC-02: Render hataları metin türünde
5. **P3** ARC-03: ADR ve uygulama özelliğinde büyüme sınırı yok

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Uzun vadeli katkıcı deneyimi. Bütün geçmiş (56 commit) 17–27 Aralık 2026 arasında.

## 15. Genel değerlendirme

Temel sağlam ve küçük. Uzun vadede sürdürülebilir, ancak ağaç yapısı ve hata türleri API kararlılığı ilan edilmeden düzeltilmeli.
