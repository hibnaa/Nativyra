# 10 · Özellik denetimi

**Puan: 36/100.** Temel form ve veri tablosu var, masaüstü uygulaması özelliklerinin çoğu eksik.

## 1. Yönetici özeti

- Hesap makinesi ve büyük metin görüntüleyici düzeyi iyi çalışıyor.
- Genel masaüstü uygulaması için gereken parçaların çoğu eksik veya kısmi.
- Proje belgeleri bu eksiklerin çoğunu zaten açıkça yazıyor.

## 2. Mevcut durum

28 özellik alanı incelendi. Yalnızca API'nin bulunması "tamamlanmış" sayılmadı: test veya çalışan örnek arandı.

## 3. İncelenen sistemler ve dosyalar

- Bütün `crates/` dizini, `docs/RUST.md`, `ABI.md`, `crates/desktop/examples`

## 4. Test ve ölçüm yöntemi

- Dışa aktarılan API taraması, örnek uygulamaların çalıştırılması, `probe` denemeleri, 10 framework'te aynı ekranın yazılması.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Özellik envanteri:

| Özellik | Durum | Not |
|---|---|---|
| Etiket, düğme, grup, panel | Tamamlanmış | Etiket küçültme varsayılanı sorunlu (LAY-04) |
| Sanal liste, tablo (sıralama, seçim, sütun) | Tamamlanmış | Sabit satır yüksekliği, yatay kaydırma yok |
| Onay kutusu, sekme, ilerleme | Kısmen | Yalnızca `Kind` anlamı ve elle çizim |
| Menü, bağlam menüsü | Kısmen | Uzun menü kaydırılamıyor (LAY-05), alt menü yok |
| Metin alanı | Kısmen | Tek satır, 512 bayt, geri alma yok |
| Kaydırıcı, açılır liste, ağaç, ipucu, diyalog | Eksik | |
| Özel bileşen | Kısmen | `Piece` ile dolgu ve metin, yeni ilkel eklenemiyor |
| Tema ve belirteçler | Tamamlanmış | Kalıtımlı renk ve köşe yarıçapı, tipografi belirteci yok |
| Animasyon ve zamanlayıcı | Eksik | FEA-02 |
| Yazı tipi | Kısmen | Sistem ailesi seçilebiliyor, uygulama içi font yükleme yok |
| Unicode, CJK, Arapça şekillendirme | Kısmen | Şekillendirme çalışıyor, RTL yerleşim aynalama yok |
| SVG, görüntü | Eksik | Render katmanında görüntü var, UI'da yok |
| Pano (metin) | Kısmen | Yapıştırma reddi (INP-01), sessiz hata (STB-01) |
| Sürükle-bırak | Kısmen | Yalnızca pencereye dosya bırakma |
| Çoklu pencere, tepsi, sistem diyaloğu | Eksik | FEA-01 |
| DPI ölçekleme | Kısmen | Kesirli ölçek testli, karma monitör denenmedi |
| Yerelleştirme | Eksik | Metin tamamen uygulamada |
| Erişilebilirlik | Kısmen | UIA ad ve eylem testli, metin aralığı yok |
| Dokunma, kalem | Eksik | INP-02 |
| Sanallaştırma | Tamamlanmış | 100 milyon satırda sabit maliyet |
| Durum yönetimi | Kısmen | Yalnızca metin sinyali, işlemsel güncelleme |
| Klavye gezinmesi | Kısmen | Sekme, ok ve Enter var, menü sınırı LAY-05 |
| Arka plan işi (`Worker`) | Tamamlanmış | İptal ve eski sonucu eleme testli |
| Uyku dönüşü, aygıt kurtarma | Deneysel | Aygıt yok etme testli, fiziksel uyku denenmedi |
| CPU'ya düşüş | Hatalı veya güvenilmez | İçerik sınırında kalıcı düşüş (GPU-02) |
| Artımlı boyama | Hatalı veya güvenilmez | REN-01 |
| Atlas küçültme durum makinesi | Gereğinden fazla karmaşık | Kalıcı yerleşim (GPU-01) gelince sadeleşebilir |
| C, C++, Python, .NET bağları | Deneysel | Başsız UI ve CPU karesi, pencere ve liste yok |

Bu kategoride zaman ölçümü uygulanmaz.

## 6. Güçlü yönler

- Var olan bileşenler erişilebilir ad, odak ve hasar takibiyle birlikte geliyor.
- Büyük veri kümesi gösterimi olgun.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [FEA-01](#fea-01) | P1 | Çoklu pencere, sistem iletişim kutuları ve tepsi yok | Statik |
| [FEA-02](#fea-02) | P1 | Animasyon, zamanlayıcı ve kare isteme API'si yok | Statik |
| [FEA-03](#fea-03) | P1 | Metin düzenleme tek satır ve 512 baytla sınırlı | Statik |
| [FEA-04](#fea-04) | P2 | Yaygın bileşenler ve yerelleştirme eksik | Statik |
| [REN-02](05-rendering-architecture.md#ren-02) | P1 | Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor | Statik |
| [LAY-01](06-layout-and-components.md#lay-01) | P1 | Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | Statik |
| [STA-02](07-startup-and-shutdown.md#sta-02) | P1 | Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor | Statik |
| [INP-02](08-input-and-latency.md#inp-02) | P2 | Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px | Statik |
| [ACC-04](18-accessibility-and-ux.md#acc-04) | P2 | Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor | Statik |

<a id="fea-01"></a>
### FEA-01 · Çoklu pencere, sistem iletişim kutuları ve tepsi yok

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:565](../../../crates/desktop/src/host.rs#L565), [crates/desktop/src/host.rs:112](../../../crates/desktop/src/host.rs#L112)
- **Açıklama:** `run` tek pencere açıyor. Dosya seçici, mesaj kutusu ve bildirim için API yok.
- **Yeniden üretim:** API incelemesi.
- **Kanıt:** `Host.native` tek `Option`.
- **Etkilenen:** Tüm masaüstü

<a id="fea-02"></a>
### FEA-02 · Animasyon, zamanlayıcı ve kare isteme API'si yok

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:575](../../../crates/desktop/src/host.rs#L575)
- **Açıklama:** Uygulama ancak başka iş parçacığından `Dispatcher` ile uyandırarak hareket üretebilir. Kare zamanı verilmiyor.
- **Yeniden üretim:** API incelemesi. Ölçüm uygulaması `tick` bu yolla yazıldı.
- **Kanıt:** `Application` özelliğinde zaman veya kare metodu yok.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="fea-03"></a>
### FEA-03 · Metin düzenleme tek satır ve 512 baytla sınırlı

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/ui/src/edit.rs:38](../../../crates/ui/src/edit.rs#L38)
- **Açıklama:** Çok satır, geri alma, çift tıkla seçim, parola alanı ve yazım denetimi yok.
- **Yeniden üretim:** API incelemesi ve `probe`.
- **Kanıt:** Sınır kodda sabit.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="fea-04"></a>
### FEA-04 · Yaygın bileşenler ve yerelleştirme eksik

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/ui/src/paint.rs:92](../../../crates/ui/src/paint.rs#L92)
- **Açıklama:** Kaydırıcı, radyo, açılır liste, ağaç, sekme kapsayıcı, ipucu, bölücü, diyalog, takvim yok. RTL ayna yerleşimi ve yerelleştirme altyapısı yok.
- **Yeniden üretim:** API incelemesi.
- **Kanıt:** `Kind` listesi ve dışa aktarılan türler.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **FEA-01:** Yol haritasının sonraki aşaması.
- **FEA-02:** Host yalnızca olay bekliyor.
- **FEA-03:** Tasarım gereği ilk sürüm sınırı.
- **FEA-04:** Kapsam.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **FEA-01:** Pencere kimlikli host, isteğe bağlı iletişim kutusu katmanı.
- **FEA-02:** İstenirse kare geri çağrısı, vsync zamanı ve azaltılmış hareket tercihi.
- **FEA-03:** Önce geri alma ve kelime hareketi, sonra çok satırlı düzenleyici.
- **FEA-04:** Uygulama talebine göre sırala: açılır liste, kaydırıcı, ağaç, ipucu.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **FEA-01:** Uygulama kapsamı.
- **FEA-02:** Akıcı geçişler ve imleç yanıp sönmesi.
- **FEA-03:** Form ve belge uygulamaları için zorunlu.
- **FEA-04:** Özellik kazancı.

## 11. Uygulama zorluğu

- **FEA-01:** Yüksek
- **FEA-02:** Orta
- **FEA-03:** Yüksek
- **FEA-04:** Yüksek

## 12. Değişiklik riskleri

- **FEA-01:** Olay yönlendirme ve sahiplik değişir.
- **FEA-02:** Boşta uyuma özelliği bozulmamalı.
- **FEA-03:** IME ve erişilebilirlikle birlikte tasarlanmalı.
- **FEA-04:** API yüzeyi büyür.

## 13. Önceliklendirilmiş öneriler

1. **P1** FEA-01: Çoklu pencere, sistem iletişim kutuları ve tepsi yok
2. **P1** FEA-02: Animasyon, zamanlayıcı ve kare isteme API'si yok
3. **P1** FEA-03: Metin düzenleme tek satır ve 512 baytla sınırlı
4. **P1** [REN-02](05-rendering-architecture.md#ren-02): Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor
5. **P1** [LAY-01](06-layout-and-components.md#lay-01): Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor
6. **P1** [STA-02](07-startup-and-shutdown.md#sta-02): Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor
7. **P2** FEA-04: Yaygın bileşenler ve yerelleştirme eksik
8. **P2** [INP-02](08-input-and-latency.md#inp-02): Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px
9. **P2** [ACC-04](18-accessibility-and-ux.md#acc-04): Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Dosya bırakma ve sistem teması değişimi elle denenmedi. Otomatik testi de yok.

## 15. Genel değerlendirme

Özellik genişliği projenin en büyük rekabet açığı. Sıra uygulama ihtiyacına göre belirlenmeli, hepsi birden hedeflenmemeli.
