# Optimizasyon yol haritası

Bu liste denetim anındaki durumu anlatır. Uygulananlar ve kalanlar [25 Uygulama durumu](25-implementation-status.md) raporunda. Her maddenin kazancı ve riski kendi raporundadır, burada tekrar edilmez.

## Ortak kökler (kazanç bir kez sayılır)

- **Metin bitmap modeli:** CPU-01, CPU-02, VRAM-01, REN-03 ve atlas dolması (GPU-02'nin bir bölümü). Önce tahliye, sonra maske biçimi.
- **Atlas yaşam döngüsü:** GPU-01, GPU-02, VRAM-03.
- **Düz ağaç:** ARC-01, CPU-03, CPU-05, LAY-02, LAY-03, ACC-01.
- **Arka uç seçimi:** MEM-01, STA-01, IDL-01, IDL-02.

## 1. Kritik problemler

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [GPU-02](03-gpu-performance.md#gpu-02) Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | P1 | Orta | ARC-02 | `app editor 512`, `frames vulkan labels 1200` |
| [STA-02](07-startup-and-shutdown.md#sta-02) Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor | P1 | Düşük | – | Yeni host testi |
| [CPU-01](01-cpu-performance.md#cpu-01) Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | P1 | Düşük | – | `headless text`, `latency.py` |
| [REN-01](05-rendering-architecture.md#ren-01) `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor | P2 | Düşük | – | `probe` fuzz: 0 uyuşmazlık |
| [INP-01](08-input-and-latency.md#inp-01) Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor | P2 | Düşük | – | `probe` |

## 2. Düşük maliyetli, yüksek kazançlı

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [BLD-01](13-build-time-and-disk-usage.md#bld-01) `rightkit-power` temiz derlemeyi yaklaşık %39 uzatıyor | P1 | Düşük | – | `raw/build-variants.csv` yöntemi |
| [CPU-02](01-cpu-performance.md#cpu-02) Sığmayan metin genişlikleri için 128 girişlik harita aynı uçurumu üretiyor | P2 | Düşük | CPU-01 | `headless text` |
| [LAY-02](06-layout-and-components.md#lay-02) Kontrolleri tek tek kaldırmak karesel | P2 | Düşük | – | `headless tree` |
| [ACC-02](18-accessibility-and-ux.md#acc-02) Erişilebilir ad ve canlı bölge değişikliği tek başına duyurulmuyor | P2 | Düşük | – | `probe` |
| [LAY-04](06-layout-and-components.md#lay-04) Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor | P2 | Düşük | – | `probe` |
| [ARC-02](11-architecture-and-code-quality.md#arc-02) Render hataları metin türünde | P2 | Düşük | – | GPU-02 ile |
| [DEP-01](14-dependency-audit.md#dep-01) Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok | P2 | Düşük | – | CI |

## 3. Orta vadeli optimizasyonlar

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [GPU-01](03-gpu-performance.md#gpu-01) Kaydırma tüm glif atlasını her karede yeniden yüklüyor | P1 | Orta | GPU-02 | `frames BACKEND scroll 8` |
| [VRAM-01](04-vram-management.md#vram-01) Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor | P2 | Orta | GPU-01 | `frames` yükleme baytı |
| [CPU-03](01-cpu-performance.md#cpu-03) Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor | P2 | Orta | ARC-01 (tam çözüm) | `headless tree data` |
| [ACC-01](18-accessibility-and-ux.md#acc-01) Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor | P2 | Orta | ACC-02 | `uia.py` |
| [STA-01](07-startup-and-shutdown.md#sta-01) GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu | P2 | Orta | – | `windows_memory.py --time` |
| [CPU-04](01-cpu-performance.md#cpu-04) CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor | P2 | Orta | – | `headless paint` |
| [MEM-01](02-memory-management.md#mem-01) GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor | P2 | Orta | CPU-04 | `external.py` |
| [VRAM-02](04-vram-management.md#vram-02) VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil | P3 | Orta | MEM-01 | `frames` çözünürlük matrisi |

## 4. Büyük mimari değişiklik gerektirenler

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [ARC-01](11-architecture-and-code-quality.md#arc-01) Ağaç, düz harita ve sıra vektörüyle temsil ediliyor | P2 | Yüksek | – | `headless tree` |
| [LAY-01](06-layout-and-components.md#lay-01) Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | P1 | Yüksek | ARC-01 | Yeni yerleşim ölçümü |
| [FEA-01](10-feature-audit.md#fea-01) Çoklu pencere, sistem iletişim kutuları ve tepsi yok | P1 | Yüksek | – | Çok pencereli bellek |
| [REN-02](05-rendering-architecture.md#ren-02) Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor | P1 | Yüksek | GPU-01, VRAM-01 | `gputime`, readback |

## 5. Eksik özellikler

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [FEA-02](10-feature-audit.md#fea-02) Animasyon, zamanlayıcı ve kare isteme API'si yok | P1 | Orta | – | `idle.py` gerilemesin |
| [FEA-03](10-feature-audit.md#fea-03) Metin düzenleme tek satır ve 512 baytla sınırlı | P1 | Yüksek | ACC-03 | `headless text` |
| [LAY-05](06-layout-and-components.md#lay-05) Pencereden uzun menünün öğelerine ulaşılamıyor | P2 | Düşük | – | `probe` |
| [INP-02](08-input-and-latency.md#inp-02) Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px | P2 | Orta | – | – |
| [FEA-04](10-feature-audit.md#fea-04) Yaygın bileşenler ve yerelleştirme eksik | P2 | Yüksek | LAY-01 | – |
| [ACC-03](18-accessibility-and-ux.md#acc-03) Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok | P1 | Yüksek | – | Elle ekran okuyucu |
| [ACC-04](18-accessibility-and-ux.md#acc-04) Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor | P2 | Orta | – | – |

## 6. Geliştirici deneyimi

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [DEX-01](19-developer-experience.md#dex-01) İlk uygulama çok fazla elle bağlama istiyor, araç desteği yok | P2 | Orta | LAY-01 | – |
| [RST-01](12-rust-performance-and-safety.md#rst-01) Uygulama geri çağrısındaki panik süreci sonlandırıyor | P3 | Düşük | – | – |
| [STB-01](15-stability-and-reliability.md#stb-01) Pano hataları sessizce yutuluyor | P3 | Düşük | – | – |
| [PRD-01](22-production-readiness.md#prd-01) Dağıtım zinciri tamamlanmamış | P1 | Orta | – | Temiz makine testi |

## 7. Test ve altyapı

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---|---|
| [TST-02](20-testing-and-quality-assurance.md#tst-02) Görsel gerileme, fuzz ve benchmark kapısı yok | P2 | Düşük | – | `probe` CI'da |
| [TST-01](20-testing-and-quality-assurance.md#tst-01) En riskli kod en az test edilen kod | P2 | Orta | ARC-02 | `cargo llvm-cov` |
| [PLT-01](17-platform-compatibility.md#plt-01) Windows 11 + NVIDIA dışında grafik doğrulaması yok | P1 | Orta | – | Aynı harness |
| [PLT-02](17-platform-compatibility.md#plt-02) Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor | P2 | Düşük | – | – |
| [PLT-03](17-platform-compatibility.md#plt-03) WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor | P3 | Orta | – | Gerçek masaüstü |
| [BLD-02](13-build-time-and-disk-usage.md#bld-02) Dağıtım için sürüm profili yok | P3 | Düşük | – | `profile-variants` |
| [DEP-02](14-dependency-audit.md#dep-02) Yinelenen sürümler ve tanımsız en düşük Rust sürümü | P3 | Düşük | – | – |
| [IDL-01](09-idle-and-power-efficiency.md#idl-01) Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor | P3 | Düşük | – | `idle.py` |

## 8. Şimdilik yapılması önerilmeyenler

| Bulgu | Önem | Zorluk | Bağımlılık | Önce/sonra ölçümü veya gerekçe |
|---|---|---|---:|---|
| [GPU-04](03-gpu-performance.md#gpu-04) Örnek verisi kareye özgü ekran boyutunu her dörtgende tekrarlıyor | P4 | Düşük | – | GPU süresi zaten 43 µs / 10k dörtgen |
| [VRAM-03](04-vram-management.md#vram-03) Örnek tamponu tam boyda büyüyor ve hiç küçülmüyor | P4 | Düşük | – | Küçük |
| [STA-03](07-startup-and-shutdown.md#sta-03) GPU modunda kapanış 126–266 ms sürüyor | P4 | Düşük | – | Yalnızca algı |
| [GPU-03](03-gpu-performance.md#gpu-03) DX12'de kare aralıkları düzensiz | P3 | Orta | – | Neden önce PresentMon ile bulunmalı |
| [CPU-05](01-cpu-performance.md#cpu-05) İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor | P3 | Orta | – | 10k altında görünmez |
| [LAY-03](06-layout-and-components.md#lay-03) Sanal liste, kendi dışındaki tüm kontrollerle doğrusal maliyetli | P3 | Düşük | – | 10k altında 0,1 ms |
| [INP-03](08-input-and-latency.md#inp-03) Metin alanı değişmese de her karede yeniden şekillendiriliyor | P3 | Düşük | – | Düşük kazanç |
| [REN-03](05-rendering-architecture.md#ren-03) Metin tam piksele yerleştiriliyor, karışım sRGB bayt uzayında | P3 | Yüksek | – | VRAM-01 sonrası |
| [REN-04](05-rendering-architecture.md#ren-04) Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor | P3 | Düşük | – | CPU-04 sonrası değerlendir |
| [IDL-02](09-idle-and-power-efficiency.md#idl-02) Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor | P3 | Orta | – | MEM-01 kararıyla |
| [IDL-03](09-idle-and-power-efficiency.md#idl-03) Örtülen pencere için ayrı işlem yok | P3 | Düşük | – | Önce ölç |
| [MEM-02](02-memory-management.md#mem-02) Her FFI UI bağlamı ayrı FontSystem yüklüyor | P3 | Düşük | – | Bağ kullanımı artınca |
| [RST-02](12-rust-performance-and-safety.md#rst-02) FFI, panikten sonra bağlamı bozuk işaretlemiyor | P3 | Düşük | – | Panik tetiklenemedi |
| [ARC-03](11-architecture-and-code-quality.md#arc-03) ADR ve uygulama özelliğinde büyüme sınırı yok | P3 | Orta | – | API kararlılığı aşamasında |
| [BLD-03](13-build-time-and-disk-usage.md#bld-03) Yerel `target/` 8,1 GB | P4 | Düşük | – | Yerel temizlik |

## Önerilen ilk dilim

1. BLD-01 (bağımsız, davranış değişmez).
2. ARC-02 + GPU-02 (tek değişiklik dizisi).
3. CPU-01 + CPU-02 (tek tahliye yapısı).
4. REN-01, INP-01, ACC-02, LAY-02 (küçük, ayrı commit'ler).
5. STA-02 (varsayılan davranışı koruyan yeni kanca).

Her adımdan sonra [24-benchmark-baseline.md](24-benchmark-baseline.md) içindeki ilgili komutlar yeniden çalıştırılmalı.
