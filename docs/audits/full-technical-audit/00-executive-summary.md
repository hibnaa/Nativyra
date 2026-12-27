# Yönetici özeti

Nativyra `082bcc0`, 27 Aralık 2026. Windows 11 Pro 26300, Ryzen 5 5600, RTX 4060. Hiçbir proje kaynağı değiştirilmedi, commit oluşturulmadı.

## Sonuç

Nativyra küçük, temiz ve hızlı bir çekirdek. Sanal tablo ve liste ağırlıklı araçlarda ölçülebilir biçimde verimli. **Üretime hazır değil:** iki tür içerik (çok sayıda benzersiz etiket ve uzun metin) performansı aniden düşürüyor veya GPU modunu kaybettiriyor. Ayrıca kapanış engellenemiyor ve genel amaçlı uygulamaların gerektirdiği özelliklerin çoğu yok.

58 bulgu: P0 0, P1 13, P2 23, P3 18, P4 4. P0 verilmedi, çünkü güvenlik açığı, veri bozulması veya tekrarlanabilir çökme bulunmadı. Üç P1 bulgusu ([GPU-02](03-gpu-performance.md#gpu-02), [STA-02](07-startup-and-shutdown.md#sta-02), [CPU-01](01-cpu-performance.md#cpu-01)) genel sürüm öncesinde çözülmeli.

## Sorular

**Ne kadar hızlı ve hafif?** 200 etiketli 1080p kare ana iş parçacığında 0,32 ms, tuştan ekrana yaklaşık bir kare (4,6 ms, 240 Hz). CPU modunda 20 MiB RAM ve 114 ms açılış. GPU modunda 130 MiB RAM ve 496 ms açılış.

**Ana darboğazlar?** Metin önbelleğinin topluca silinmesi, atlasın kaydırmada baştan yüklenmesi, Vulkan başlangıcı ve her karede tam ağaç dolaşımı.

**CPU / RAM / GPU / VRAM düzeyi?**

| Durum (800×600 veya belirtilen) | Vulkan | CPU modu |
|---|---|---:|
| Çalışma kümesi / özel | 130 / 151 MiB | 20 / 5,5 MiB |
| VRAM ayrılmış / commit | 39 / 86 MiB (1080p: 73 / 120) | 0 |
| Boşta CPU | 1,1 ms/sn, 230 uyanma | 0 |
| 60 Hz kaydırma CPU | 42 ms/sn | 46 ms/sn |
| GPU süresi, 200 düğme, 1080p | 14 µs (yeniden kurulan boru hattı) | – |

**Mimari uzun vadede sürdürülebilir mi?** Evet, koşullu. Katmanlar ve `unsafe` disiplini sağlam. API kararlılığından önce ağaç veri yapısı, tipli render hataları ve yerleşim ağacı çözülmeli.

**Rakiplere göre güçlü ve zayıf yanlar?** Güçlü: kaydırması doğrulanan 7 framework içinde en düşük kaydırma CPU'su, CPU modunun hafifliği, satır sayısından bağımsız tablo. Zayıf: özellik genişliği, otomatik yerleşim, platform kanıtı, GPU modunda egui ve Slint'in iki katı RAM.

**Büyük ve karmaşık uygulamada kullanılabilir mi?** Büyük veri kümesi için evet. Çok bileşenli, çok pencereli, belge düzenleyen uygulama için hayır.

**Düşük donanımda?** Bellek açısından CPU modu çok uygun. Büyük saydam alan veya 4K'da CPU modu yavaş (tam ekran saydam 62 ms). Entegre GPU ve zayıf işlemci denenmedi.

**Üretime hazır mı?** Hayır.

**Profesyonel kullanımın önündeki engeller?** [STA-02](07-startup-and-shutdown.md#sta-02), [GPU-02](03-gpu-performance.md#gpu-02), [PLT-01](17-platform-compatibility.md#plt-01), [ACC-03](18-accessibility-and-ux.md#acc-03), [LAY-01](06-layout-and-components.md#lay-01), [FEA-01](10-feature-audit.md#fea-01), [FEA-03](10-feature-audit.md#fea-03), [PRD-01](22-production-readiness.md#prd-01).

**Rekabetçi olmak için ne gerekli?** Önce yukarıdaki doğruluk işleri, sonra yerleşim ağacı, çok satırlı metin, çoklu pencere ve en az Intel/AMD Windows ile gerçek Linux doğrulaması. Alternatif ve daha gerçekçi yol: veri yoğun Windows araçlarına odaklanmak.

## En değerli 10 iyileştirme

| Sıra ve bulgu | Beklenen etki |
|---|---|
| 1. [BLD-01](13-build-time-and-disk-usage.md#bld-01) `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor | Temiz derlemede ölçülmüş %39 |
| 2. [GPU-02](03-gpu-performance.md#gpu-02) Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | GPU modunun kaybolmasını önler |
| 3. [GPU-01](03-gpu-performance.md#gpu-01) Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Kaydırma CPU'sunda ölçülmüş 0,85–80 ms/kare üst sınır |
| 4. [CPU-01](01-cpu-performance.md#cpu-01) Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Metin yoğun karede ölçülmüş yaklaşık 24 ms |
| 5. [CPU-02](01-cpu-performance.md#cpu-02) Sığmayan metin genişlikleri için 128 girişlik harita aynı uçurumu üretiyor | Kısaltılmış metinde 2–8 ms/kare, CPU-01 ile aynı iş |
| 6. [REN-01](05-rendering-architecture.md#ren-01) `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor | Bayat piksel hatası, birkaç satır |
| 7. [LAY-02](06-layout-and-components.md#lay-02) Kontrolleri tek tek kaldırmak karesel | 10k silmede 2,3 s → ms düzeyi |
| 8. [VRAM-01](04-vram-management.md#vram-01) Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor | Metin verisinde tahmini 4 kat |
| 9. [ACC-01](18-accessibility-and-ux.md#acc-01) Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor | 10k kontrolde ölçülmüş yaklaşık 7,5 ms/kare |
| 10. [STA-01](07-startup-and-shutdown.md#sta-01) GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu | Açılışta tahmini en çok 135 ms |

CPU-01, CPU-02 ve VRAM-01 aynı kökü paylaşır. GPU-01 ve VRAM-01 aynı yükleme baytlarını azaltır. Kazançlar toplanmamalıdır.

## Korunması gereken avantajlar

- Olay güdümlü döngü ve boşta sıfır framework uyanması
- Tek çizim çağrılı GPU yolu ve aynı sahneyi kullanan CPU referansı
- Satır sayısından bağımsız sanallaştırma ve bayat kimlik reddi
- `unsafe` kodun yalnızca FFI'da olması
- GPU'suz 3,5 MB derleme seçeneği
- Ölçülmemişi iddia etmeyen belgeler

## Puanlar

Puanlar uzman yargısıdır, formül değildir. 50 "deneysel kullanım", 70 "kısıtlı üretim", 85 "olgun" anlamına gelir. Ağırlıksız ortalama **60/100**.

| Kategori | Puan | Gerekçe |
|---|---:|---|
| [01 CPU performansı](01-cpu-performance.md) | 76 | Küçük ve orta arayüzde çok hızlı. Önbellek sınırı aşılınca keskin uçurum var. |
| [02 Bellek yönetimi](02-memory-management.md) | 62 | CPU modu örnek düzeyde hafif, GPU modu sürücü nedeniyle ağır. Sızıntı bulunmadı. |
| [03 GPU performansı](03-gpu-performance.md) | 68 | Tek çizim çağrısı çok ucuz. Atlas yeniden yüklemesi ve kalıcı CPU'ya düşüş puanı indiriyor. |
| [04 VRAM yönetimi](04-vram-management.md) | 60 | Sahne verisi küçük, swapchain ve sürücü payı büyük, metin biçimi verimsiz. |
| [05 Render mimarisi](05-rendering-architecture.md) | 58 | Sade ve tutarlı iki arka uç. İlkel kümesi dar, artımlı boyamada bir hata var. |
| [06 Yerleşim ve bileşenler](06-layout-and-components.md) | 48 | Sanallaştırma çok iyi. Gerçek bir yerleşim ağacı yok. |
| [07 Başlangıç ve kapanış](07-startup-and-shutdown.md) | 64 | CPU modu çok hızlı açılıyor. GPU modu 458 ms ve kapanış engellenemiyor. |
| [08 Girdi ve gecikme](08-input-and-latency.md) | 76 | Gecikme bir kare düzeyinde. Yapıştırma ve dokunma eksikleri var. |
| [09 Boşta çalışma ve güç](09-idle-and-power-efficiency.md) | 84 | Framework gerçekten uyuyor. Kalan uyanmalar sürücüden. |
| [10 Özellik denetimi](10-feature-audit.md) | 36 | Temel form ve veri tablosu var, masaüstü uygulaması özelliklerinin çoğu eksik. |
| [11 Mimari ve kod kalitesi](11-architecture-and-code-quality.md) | 72 | Katmanlar temiz ve küçük. Düz veri yapısı ve metin türünde hatalar sınır koyuyor. |
| [12 Rust performansı ve güvenliği](12-rust-performance-and-safety.md) | 90 | `unsafe` yalnızca FFI sınırında, Miri'nin çalıştırabildiği testler temiz. |
| [13 Derleme süresi ve disk](13-build-time-and-disk-usage.md) | 60 | Artımlı derleme 4–5 s. Tek bir bağımlılık temiz derlemeyi %39 uzatıyor. |
| [14 Bağımlılık denetimi](14-dependency-audit.md) | 64 | Bilinen açık yok, lisanslar izin verici. Grafik geniş, CI denetimi yok. |
| [15 Kararlılık ve güvenilirlik](15-stability-and-reliability.md) | 66 | Çökme, sızıntı veya kilitlenme bulunmadı. İçerik sınırı aygıt hatası sayılıyor. |
| [16 Ölçeklenebilirlik ve stres](16-scalability-and-stress-tests.md) | 64 | Veri ölçeğinde mükemmel, görünür öğe ve kontrol ölçeğinde sınırlı. |
| [17 Platform uyumluluğu](17-platform-compatibility.md) | 38 | Tek donanım ailesinde doğrulandı. Belge bunu dürüstçe söylüyor. |
| [18 Erişilebilirlik ve kullanıcı deneyimi](18-accessibility-and-ux.md) | 46 | UIA temeli çalışıyor. Metin, sistem tercihleri ve ekran okuyucu eksik. |
| [19 Geliştirici deneyimi](19-developer-experience.md) | 50 | API küçük ve belgeli, uygulama yazmak çok elle iş istiyor. |
| [20 Test ve kalite güvencesi](20-testing-and-quality-assurance.md) | 60 | Testler anlamlı, en riskli katmanlar kapsam dışında. |
| [21 Framework karşılaştırması](21-framework-comparison.md) | 58 | Kaydırma CPU'sunda en iyi, GPU modunda bellekte orta, özelliklerde geride. |
| [22 Üretime hazırlık](22-production-readiness.md) | 28 | Geliştirme önizlemesi. Ürün için kullanıma hazır değil. |
