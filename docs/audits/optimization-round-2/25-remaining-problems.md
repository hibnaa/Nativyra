# 25 · Kalan sorunlar

| Öncelik | Sorun | Bilinen |
|---|---|---|
| P2 | Görünür `Auto` Vulkan penceresi boşta ~228 kez/s uyanıyor | Sürücü iş parçacıkları. `Adaptive` çözüyor, varsayılan kararı bekliyor |
| P2 | GPU penceresi ~137 MiB özel bellek | Çoğu sürücüde |
| P2 | AMD, Intel, Windows 10, Wayland, gerçek macOS penceresi | Donanım yok. `portable.py` hazır |
| P3 | GPU'yu bırakıp geri alma başına 7 handle (Vulkan), 2–3 (DX12) | Bellek sabit. Türlerine göre sayıldı: her yüklemede kalan mutant ve section çiftlerinin adı yalnızca NVIDIA'nın ekran kaydı kitaplığı `nvspcap64.dll` içinde bulundu. Kalan birkaç olay nesnesinin sahibi bilinmiyor. Bizim kodumuzda düzeltilecek bir yer bulunmadı |
| P3 | GPU bırakıldıktan sonra 46–120 MiB özel bellek kalıyor | Sürücü kitaplıkları yüklü kalıyor. Simge durumunda 46, `Adaptive` dönüşünde ~120 MiB |
| P3 | Yoğun metnin ilk karesi 33 ms (1500 yeni etiket) | Tek iş parçacığında şekillendirme |
| P3 | Gölge ebeveyn sınırında kesiliyor | Kırpma kuralı gölgeye de uygulanıyor |
| P3 | Tablo C arayüzünde yok, sütunlar sürüklenerek taşınamıyor | – |
| P3 | GPU'yu geri verme ve hızlı açılış yalnızca Windows'ta | Diğer sistemlerde ölçüm yok |
| P4 | Liste kaydırma +0,3–0,5 µs, ağaç kurma +%10–13 (1.000–10.000 kontrol) | Özelliğin bedeli olarak kabul edildi |

1. turdan kalanlar: gerçek ekran okuyucu, dokunmatik, fiziksel uyku, imza ve kurulum programı.
