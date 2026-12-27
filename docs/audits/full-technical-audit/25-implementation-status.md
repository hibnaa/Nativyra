# Uygulama durumu

Denetim `082bcc0` üzerinde yapıldı. Düzeltmeler `feature/audit-fixes` dalında, `c073be0` ile son haline geldi. 58 bulgunun 44'ü giderildi, 12'si kısmen giderildi, 2'si uygulanmadı.

- **Giderildi:** bulgunun önerisi uygulandı ve testle ya da ölçümle doğrulandı.
- **Kısmen:** kalan bölüm tabloda yazıyor.
- **Uygulanmadı:** gerekçesi tabloda yazıyor.

## Bulgular

| Bulgu | Durum | Sonuç veya kalan iş |
|---|---|---|
| ACC-01 | Giderildi | Yardımcı teknolojiye yalnızca değişen düğümler gidiyor |
| ACC-02 | Giderildi | Ad ve canlı bölge değişikliği kare beklemeden duyuruluyor, UI Automation testi var. `probe` hâlâ `DEFECT` yazar, çünkü kare istenmesini arıyor |
| ACC-03 | Kısmen | İmleç, seçim ve karakter konumları UI Automation ile okunuyor. Gerçek ekran okuyucuyla denenmedi |
| ACC-04 | Giderildi | Karşıtlık, metin ölçeği ve hareket tercihi okunuyor, `Ui::set_text_scale` var |
| ARC-01 | Giderildi | Kontroller bağlı bir arenada |
| ARC-02 | Giderildi | Hatalar `PresentError` ile türlendirildi |
| ARC-03 | Giderildi | Yeni bildirimler `Application::event` ve `control` üzerinden geliyor, ADR metinleri ARCHITECTURE.md içinde |
| BLD-01 | Giderildi | `rightkit-power` Windows'ta kalktı, temiz sürüm derlemesi 162 s yerine 107 s |
| BLD-02 | Giderildi | Paketler LTO ve statik çalışma zamanıyla derleniyor |
| BLD-03 | Kısmen | Yerel klasör. Depoda düzeltilecek bir şey yok, `cargo clean` yeterli |
| CPU-01 | Giderildi | 1600 farklı etiket 34 ms yerine 0,45 ms |
| CPU-02 | Giderildi | 140 küçültülen etiket 3,1 ms yerine 0,09 ms |
| CPU-03 | Giderildi | Çoğu ekran dışında 10.000 kontrol 0,84 ms yerine 0,25 ms |
| CPU-04 | Giderildi | 1080p yarı saydam ekran 21,3 ms yerine 1,4 ms. Tek iş parçacığında kaldı |
| CPU-05 | Giderildi | 10.000 kontrolde işaretçi hareketi 200 µs yerine 31 µs, hâlâ doğrusal |
| DEP-01 | Kısmen | CI denetliyor. Bakımsız geçişli paketler yukarı akışa bağlı. Yeni `RUSTSEC-2026-0724` (`zbus`) için yükseltme yolu yok, denetim işi bu yüzden kırmızı |
| DEP-02 | Giderildi | En düşük Rust sürümü 1.98 olarak bildirildi |
| DEX-01 | Kısmen | Form kurucusu, yerleşim ve örnekler var. Canlı yenileme, denetleyici ve proje şablonu yok |
| FEA-01 | Giderildi | Çoklu pencere, iletişim kutuları ve bildirim alanı simgesi |
| FEA-02 | Giderildi | Kare isteme, zamanlayıcı ve geçişler |
| FEA-03 | Giderildi | 1 MiB'a kadar çok satırlı düzenleyici, zengin metin, geri alma |
| FEA-04 | Giderildi | Form bileşenleri, ağaç, menüler, değiştirilebilir metinler ve sağdan sola yerleşim |
| GPU-01 | Giderildi | Kaydırmada kare başına yükleme 1.003.200 bayt yerine 5.833 bayt |
| GPU-02 | Giderildi | Atlas dört sayfaya büyüyor, büyük görüntüler bölünüyor |
| GPU-03 | Giderildi | DX12 kare aralığı p50/p99: 1,1/4,0 ms yerine 4,2/4,7 ms, yani 240 Hz ile düzenli |
| GPU-04 | Giderildi | Ekran boyutu paylaşılan veride |
| IDL-01 | Uygulanmadı | Vulkan sürücüsünün iş parçacıkları uyanıyor: 257 ve 260 uyanma/s. DX12'de 94, CPU modunda 0. Uygulama `WindowOptions::renderer` ile seçebilir |
| IDL-02 | Kısmen | Seçim uygulamaya bırakıldı, `Auto` kendiliğinden geçmiyor |
| IDL-03 | Giderildi | Tamamen örtülen pencere çizilmiyor |
| INP-01 | Giderildi | Yapıştırılan metin temizleniyor |
| INP-02 | Giderildi | Dokunma, kalem ve sistem tekerlek ayarı. Fiziksel dokunmatik donanımda denenmedi |
| INP-03 | Giderildi | Değişmeyen 512 karakterlik alan 244 µs yerine 5,6 µs |
| LAY-01 | Giderildi | Satır, sütun, ızgara, yığın ve içerikten boyut |
| LAY-02 | Giderildi | 10.000 kontrolü tek tek kaldırmak 3,5 s yerine 1,8 ms |
| LAY-03 | Giderildi | 100.000 başka kontrolle liste kaydırma 1,7 ms yerine 2,4 µs |
| LAY-04 | Giderildi | Etiketler üç noktayla bitiyor. `probe` alt düzey `fitted_label` işlevini denediği için hâlâ `DEFECT` yazar |
| LAY-05 | Giderildi | Uzun menü kayıyor, 40 öğenin 40'ına ulaşılıyor |
| MEM-01 | Kısmen | Tek pencere özel bellek 153,5 MiB yerine 139,0 MiB. Dört pencere 362 MiB yerine 225 MiB. Kalan sürücüye ait |
| MEM-02 | Giderildi | Aynı iş parçacığındaki bağlamlar yazı tiplerini paylaşıyor |
| PLT-01 | Kısmen | CI, WARP ve lavapipe üzerinde GPU testlerini çalıştırıyor. AMD, Intel ve gerçek macOS penceresi denenmedi |
| PLT-02 | Giderildi | Eksik kitaplığın adı hata olarak bildiriliyor |
| PLT-03 | Kısmen | Neden WSLg birleştiricisinin çökmesi. Gerçek bir Wayland masaüstünde denenmedi |
| PRD-01 | Kısmen | Statik çalışma zamanı ve lisans metinleri var. İmza, kurulum programı ve paket kaydı yok |
| REN-01 | Giderildi | `probe`: 24.000 karede 0 uyuşmazlık, önce 27 |
| REN-02 | Giderildi | Kenarlık, geçiş, gölge, görüntü, çizgi ve çokgen |
| REN-03 | Uygulanmadı | Glifler zaten çeyrek piksele yerleşiyor. Doğrusal karışım metin görünümünü değiştirir ve kazancı gösterilmedi |
| REN-04 | Giderildi | CPU yolu en çok dört ayrı dikdörtgen boyuyor. GPU'da kısmi çizim yararlı bulunmadı |
| RST-01 | Giderildi | Panikte durum kaydediliyor |
| RST-02 | Giderildi | Panikten sonra bağlam kapatılıyor |
| STA-01 | Kısmen | İçerik 424 ms yerine 415 ms (medyan, 12 çift). Kalan sürücü kurulumu |
| STA-02 | Giderildi | Uygulama kapanma ve oturum sonuna yanıt veriyor. Gerçek oturum kapatma denenmedi |
| STA-03 | Giderildi | Pencere yaklaşık 10 ms içinde gizleniyor. Sürecin bitmesi 367 ms yerine 319 ms |
| STB-01 | Giderildi | Pano hataları bildiriliyor |
| TST-01 | Giderildi | GPU, pencere ve kurtarma yolları test ediliyor |
| TST-02 | Kısmen | Rastgele karşılaştırmalar ve zamanlanmış ölçüm var. Eşikli bir ölçüm kapısı yok |
| VRAM-01 | Giderildi | Metin tek baytlık maske olarak saklanıyor |
| VRAM-02 | Kısmen | 1080p'de Vulkan 73 MiB yerine 55–63 MiB, DX12 78 MiB yerine 66 MiB. Kalan swapchain |
| VRAM-03 | Giderildi | Örnek tamponu ikinin katlarıyla büyüyor |

## Son ölçüm

Aynı makinede, aynı araçla, eski ve yeni sürüm dönüşümlü çalıştırıldı. Ham veriler `benchmark-data/raw/after/` içinde. Bilgisayarda başka uygulamalar açıktı, bu yüzden 1,2 katın altındaki farklar yorumlanmadı. 162/107 s derleme, dört pencereli bellek ve pencerenin 10 ms'de gizlenmesi geliştirme sırasında ayrı ölçüldü.

| Ölçüm | Önce | Sonra |
|---|---:|---:|
| GL kaydırma, 1080p | 7,5 ve 8,6 kare/s | 195 ve 194 kare/s |
| DX12 kaydırma, 1080p | 159 ve 141 kare/s | 241 ve 241 kare/s |
| Vulkan kaydırma, CPU/kare | 1,74 ve 1,75 ms | 0,71 ve 0,49 ms |
| 600 yoğun etikette tuştan piksele, tekrar | 7,9–9,0 ms | 4,1–5,3 ms |
| 1500 yoğun etikette tuştan piksele, tekrar | 25,5–30,1 ms | 4,3–8,0 ms |
| Basit sahnede tuştan piksele, p50 | 4,1–4,5 ms | 4,1–4,6 ms |

## Bedeller

- Kontrol başına bellek 100.000 kontrolde 380 bayttan 570 bayta çıktı. Ağaç bağlantıları ve yeni alanlar yer tutuyor.
- 64–120 küçültülmüş etiketli sahne 1,2–1,4 kat yavaşladı (120 etikette 64 µs yerine 78 µs). Eski önbellek yalnızca bu kadar az etikette hızlıydı.
- Önbellekteki bir etiketi bulmak 0,1 µs yerine 0,2 µs sürüyor.
- DX12 artık ekrandan hızlı kare sunmuyor.
- Simge durumundaki pencere GPU belleğini bırakmıyor. Bu, eski sürümde de böyleydi.

## Doğrulanamayanlar

Gerçek uyku, oturum kapatma, dokunmatik ekran, kalem, ekran okuyucular, AMD ve Intel ekran kartları ile gerçek bir macOS penceresi denenmedi. macOS kodu CI'da derleniyor ve testleri geçiyor.
