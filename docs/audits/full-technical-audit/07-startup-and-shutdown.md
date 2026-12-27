# 07 · Başlangıç ve kapanış

**Puan: 64/100.** CPU modu çok hızlı açılıyor. GPU modu 458 ms ve kapanış engellenemiyor.

## 1. Yönetici özeti

- CPU modunda ekranda doğru içerik 114 ms, GPU modunda 496 ms.
- GPU modunda sürenin yaklaşık 420 ms'i Vulkan örneği, aygıt ve swapchain.
- Kapanış güvenilir (25/25 temiz çıkış), ancak uygulama kapanmayı durduramıyor.

## 2. Mevcut durum

- Font taraması ayrı iş parçacığında, pencere ve aygıt kurulumuyla çakıştırılmış.
- Pencere görünmez açılıyor, ilk karede gösteriliyor.
- Tek boru hattı, derlemesi 1–9 ms. Boru hattı önbelleğine gerek yok.

## 3. İncelenen sistemler ve dosyalar

- `crates/desktop/src/host.rs` (`open`, `run`), `crates/render/src/gpu.rs` (`desktop`, `present`)

## 4. Test ve ölçüm yöntemi

- Projenin `startup-probe` özelliğiyle aşama zamanları, 7 yeni süreç.
- Ekran görüntüsü tabanlı ilk doğru içerik (`ttff.py`, yaklaşık 17 ms çözünürlük, 3 tekrar).
- Gerçek soğuk başlangıç (yeniden başlatma veya disk önbelleği temizleme) yapılmadı. Bütün değerler sıcak önbellekli.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Mod (7 çalıştırma) | window p50 ms | instance p50 ms | adapter p50 ms | device p50 ms | pipeline p50 ms | surface p50 ms | submit p50 ms | present p50 ms | present min–maks |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| dx12 | 36 | 47 | 244 | 307 | 316 | 365 | 369 | 369 | 364–577 |
| vulkan | 38 | 173 | 185 | 223 | 224 | 464 | 465 | 465 | 454–497 |
| auto | 37 | 174 | 186 | 224 | 224 | 457 | 458 | 458 | 450–473 |

İlk doğru içerik, diğer framework'lerle birlikte [21-framework-comparison.md](21-framework-comparison.md) içinde.

Ham veri: [startup-stages.csv](benchmark-data/raw/startup-stages.csv), [comparison-ttff.csv](benchmark-data/raw/comparison-ttff.csv), [comparison-startup.csv](benchmark-data/raw/comparison-startup.csv), [stress-app.txt](benchmark-data/raw/stress-app.txt).

## 6. Güçlü yönler

- Belgelenen yaklaşık 495 ms ilk sunum değeriyle uyumlu, bu koşuda biraz daha iyi (458 ms).
- Pencere 37 ms'de hazır.
- Kaynak bırakma sırası doğru: swapchain, yeni yüzeyden önce düşürülüyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [STA-02](#sta-02) | P1 | Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor | Statik |
| [STA-01](#sta-01) | P2 | GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu | Ölçülmüş |
| [STA-03](#sta-03) | P4 | GPU modunda kapanış 126–266 ms sürüyor | Ölçülmüş |
| [MEM-01](02-memory-management.md#mem-01) | P2 | GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor | Ölçülmüş |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |

<a id="sta-02"></a>
### STA-02 · Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:410](../../../crates/desktop/src/host.rs#L410), [crates/desktop/src/host.rs:351](../../../crates/desktop/src/host.rs#L351)
- **Açıklama:** Kapat düğmesi doğrudan döngüyü bitiriyor, oturum sonu uygulamaya haber verilmeden onaylanıyor. Kaydedilmemiş veri için soru sorulamaz.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** `Application` metot listesinde kapanış olayı yok.
- **Etkilenen:** Tüm masaüstü platformları

<a id="sta-01"></a>
### STA-01 · GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Orta
- **Konum:** [crates/render/src/gpu.rs:122](../../../crates/render/src/gpu.rs#L122), [crates/desktop/src/host.rs:140](../../../crates/desktop/src/host.rs#L140)
- **Açıklama:** Pencere 37 ms'de hazır, ilk sunum 458 ms'de. Ana iş parçacığı bu sürede kapalı.
- **Yeniden üretim:** `python tests/windows_memory.py <startup-probe exe> 7 --time`.
- **Kanıt:** Auto p50: pencere 37,4, örnek 174, aygıt 224, yüzey 457, sunum 458 ms. DX12 369 ms. Ekranda doğru içerik: GPU 496 ms, CPU 114 ms.
- **Etkilenen:** Windows, NVIDIA'da ölçüldü

<a id="sta-03"></a>
### STA-03 · GPU modunda kapanış 126–266 ms sürüyor

- **Önem:** P4 · **Tür:** Ölçülmüş · **Güven:** Orta
- **Konum:** [crates/desktop/src/host.rs:337](../../../crates/desktop/src/host.rs#L337)
- **Açıklama:** Pencere kapandıktan sonra sürücü çözülmesi süreci bekletiyor.
- **Yeniden üretim:** `external.py`, `stress.py`.
- **Kanıt:** 8 tekrar p50 256 ms (en az 126, en çok 266). 25 aç/kapa döngüsünde hata yok. CPU modu 68 ms.
- **Etkilenen:** Windows GPU

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **STA-02:** `Application` özelliğinde kapanış kancası yok. Yalnızca `Drop` ile geç temizlik mümkün.
- **STA-01:** Örnek/bağdaştırıcı yaklaşık 148 ms, aygıt 38 ms, yüzey 234 ms. Hepsi ana iş parçacığında ardışık.
- **STA-03:** Vulkan aygıtı ve sürücü DLL çözülmesi.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **STA-02:** `close_requested(&mut self, ui) -> bool` benzeri kanca, varsayılanı mevcut davranış.
- **STA-01:** Örnek ve aygıtı pencereyle eşzamanlı kur. DX12'yi başlangıç açısından yeniden değerlendir. Araştırma: ilk kareyi CPU ile gösterme.
- **STA-03:** Pencereyi önce gizle.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **STA-02:** Veri kaybı riskini kaldırır.
- **STA-01:** Tahmin: paralel örnek kurulumuyla en çok yaklaşık 135 ms. Ölçülmüş fark: DX12 yaklaşık 89 ms daha hızlı.
- **STA-03:** Algılanan süre. Gerçek süre değişmez.

## 11. Uygulama zorluğu

- **STA-02:** Düşük
- **STA-01:** Orta
- **STA-03:** Düşük

## 12. Değişiklik riskleri

- **STA-02:** Varsayılan korunursa düşük.
- **STA-01:** Aynı pencerede CPU ve GPU yüzeyi geçişi çakışabilir.
- **STA-03:** Yok denecek kadar az.

## 13. Önceliklendirilmiş öneriler

1. **P1** STA-02: Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor
2. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
3. **P2** STA-01: GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu
4. **P2** [MEM-01](02-memory-management.md#mem-01): GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor
5. **P4** STA-03: GPU modunda kapanış 126–266 ms sürüyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Soğuk disk önbelleğiyle ilk açılış. DX12'nin ilk koşusu 577 ms, sonrakiler yaklaşık 369 ms, yani soğuk etkisi belirgin olabilir.
- Ayrı etkileşime hazır (TTI) ölçümü yok. Host içerikle aynı anda olay işlemeye başlıyor.

## 15. Genel değerlendirme

CPU modu çok iyi. GPU modunda kazanç wgpu/Vulkan kurulumunu paralelleştirmekte. STA-02 performanstan bağımsız olarak önce çözülmeli.
