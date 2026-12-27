# 19 · Geliştirici deneyimi

**Puan: 50/100.** API küçük ve belgeli, uygulama yazmak çok elle iş istiyor.

## 1. Yönetici özeti

- Dışarıdan bakan biri örneği ilk denemede çalıştırabiliyor.
- Asıl zorluk ikinci adımda: kaydırma, sürükleme, menü ve yerleşim elle bağlanıyor.
- Belgeler dürüst ve ayrıntılı, ancak örnek sayısı iki.

## 2. Mevcut durum

- `cargo run --release --example calculator` tek komut. `docs/RUST.md` yaklaşık 1.500 kelime.
- Hatalar: çoğu kurucu `Option` veya `bool` döndürüyor, neden bilgisi yok.

## 3. İncelenen sistemler ve dosyalar

- `README.md`, `docs/RUST.md`, `ABI.md`, `crates/desktop/examples`, `crates/desktop/src/lib.rs`

## 4. Test ve ölçüm yöntemi

- Aynı ekran 10 framework'te yazıldı (kaynaklar: [comparison](benchmark-data/comparison/README.md)).
- Tek kişilik uzman değerlendirmesi. Kullanıcı araştırması değil.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Zaman ölçümü: artımlı debug derleme 4,0–4,7 s, `cargo check` 1,0 s. Ham veri: [incremental.csv](benchmark-data/raw/incremental.csv).

## 6. Güçlü yönler

- API küçük, adlar tutarlı.
- Kimlik tabanlı model ödünç alma sorunlarını azaltıyor.
- Bayat kimlikler sessiz hata yerine reddediliyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [DEX-01](#dex-01) | P2 | İlk uygulama çok fazla elle bağlama istiyor, araç desteği yok | Statik |
| [LAY-01](06-layout-and-components.md#lay-01) | P1 | Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | Statik |
| [FEA-04](10-feature-audit.md#fea-04) | P2 | Yaygın bileşenler ve yerelleştirme eksik | Statik |
| [PRD-01](22-production-readiness.md#prd-01) | P1 | Dağıtım zinciri tamamlanmamış | Statik + ölçülmüş |

<a id="dex-01"></a>
### DEX-01 · İlk uygulama çok fazla elle bağlama istiyor, araç desteği yok

- **Önem:** P2 · **Tür:** Statik · **Güven:** Orta
- **Konum:** [docs/RUST.md:1](../../../docs/RUST.md#L1), [crates/desktop/examples/calculator.rs:191](../../../crates/desktop/examples/calculator.rs#L191)
- **Açıklama:** Kaydırma, sürükleme, menü kapatma ve sınırlar uygulamada elle iletiliyor. Şablon, denetleyici, sıcak yeniden yükleme ve yayımlanmış paket yok.
- **Yeniden üretim:** Karşılaştırma uygulamasının yazımı.
- **Kanıt:** Yalnızca iki örnek. Kaydırılan liste için `layout`, `scroll` ve `show` elle yazıldı.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **DEX-01:** LAY-01 ve kapsayıcı bileşen eksikliği.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **DEX-01:** `Table` ve `VirtualList` için varsayılan olay yönlendirme, daha çok örnek.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **DEX-01:** Öğrenme eğrisi.

## 11. Uygulama zorluğu

- **DEX-01:** Orta

## 12. Değişiklik riskleri

- **DEX-01:** Örtük davranış artar.

## 13. Önceliklendirilmiş öneriler

1. **P1** [LAY-01](06-layout-and-components.md#lay-01): Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor
2. **P1** [PRD-01](22-production-readiness.md#prd-01): Dağıtım zinciri tamamlanmamış
3. **P2** DEX-01: İlk uygulama çok fazla elle bağlama istiyor, araç desteği yok
4. **P2** [FEA-04](10-feature-audit.md#fea-04): Yaygın bileşenler ve yerelleştirme eksik

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Yeni başlayan kullanıcıyla öğrenme süresi.
- rust-analyzer deneyimi ölçülmedi.

## 15. Genel değerlendirme

Küçük araçlar için kullanılabilir. Orta ölçekli uygulamada tekrar eden bağlama kodu yük olur.
