# 17 · Platform uyumluluğu

**Puan: 38/100.** Tek donanım ailesinde doğrulandı. Belge bunu dürüstçe söylüyor.

## 1. Yönetici özeti

- Windows 11 x64 + NVIDIA doğrulandı.
- Bu denetimde ek olarak WSLg Wayland'de varsayılan mod pencere açtı (kullanılan bağdaştırıcı adı kaydedilmedi), Linux'ta tüm testler geçti.
- Diğer her şey "derleniyor" düzeyinde.

## 2. Mevcut durum

| Hedef | Kanıt |
|---|---|
| Windows 11 x64, RTX 4060 | Derleme, testler, UIA, DX12/Vulkan/OpenGL/CPU penceresi |
| Linux x64 (Ubuntu 24.04, WSLg) | Derleme, 40 test, Wayland + varsayılan mod çalıştı (bağdaştırıcı doğrulanmadı), X11 kütüphane eksikliğiyle kapandı, Wayland + CPU modu bağlantı hatası |
| macOS | Yalnızca proje CI'ı (denetimde çalıştırılmadı) |
| Windows 10, ARM64, AMD, Intel | Kanıt yok |
| Android, iOS | Host yok |

## 3. İncelenen sistemler ve dosyalar

- `PLATFORM_SUPPORT.md`, `.github/workflows/native.yml`, `crates/desktop/src/host.rs`

## 4. Test ve ölçüm yöntemi

- WSL'de geçici dizinde derleme ve test (silindi), sistem paketi kurulmadı.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

```text
tivyra v0.1.0-dev.1 (/var/tmp/nvaudit/src/crates/desktop)
    Finished `release` profile [optimized] target(s) in 1m 51s
build 104.91s
-rwxr-xr-x 2 root root 21771528 Dec 27 13:13 /var/tmp/nvaudit/t/release/examples/calculator
-rwxr-xr-x 2 root root 21786488 Dec 27 13:13 /var/tmp/nvaudit/t/release/examples/lines
LINUXDONE
wayland [--cpu] exited rc=1
Io error: Broken pipe (os error 32)
Io error: Broken pipe (os error 32)
Error: ExitFailure(1)
x11 [--cpu] exited rc=101
thread 'main' (5770) panicked at /var/tmp/nvaudit/ch/registry/src/index.crates.io-1949cf8c6b5b557f/xkbcommon-dl-0.4.2/src/x11.rs:59:28:
Library libxkbcommon-x11.so could not be loaded.
wayland [] alive rss=103.301MiB threads=4 idle_ticks_5s=0
libEGL warning: failed to get driver name for fd -1
libEGL warning: MESA-LOADER: failed to retrieve device information
x11 [] exited rc=101
thread 'main' (5852) panicked at /var/tmp/nvaudit/ch/registry/src/index.crates.io-1949cf8c6b5b557f/xkbcommon-dl-0.4.2/src/x11.rs:59:28:
Library libxkbcommon-x11.so could not be loaded.
```

Ham veri: [linux-wsl.txt](benchmark-data/raw/linux-wsl.txt), [linux-run.txt](benchmark-data/raw/linux-run.txt), [cargo-test.txt](benchmark-data/raw/cargo-test.txt).

## 6. Güçlü yönler

- Platforma özgü kod az, `cfg` kullanımı dar.
- Destek belgesi doğrulanmamış hedefi açıkça ayırıyor.
- CPU yolu GPU'suz makinede çalışma sağlıyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [PLT-01](#plt-01) | P1 | Windows 11 + NVIDIA dışında grafik doğrulaması yok | Statik + ölçülmüş |
| [PLT-02](#plt-02) | P2 | Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor | Ölçülmüş |
| [PLT-03](#plt-03) | P3 | WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor | Ölçülmüş (neden hipotez) |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [IDL-01](09-idle-and-power-efficiency.md#idl-01) | P3 | Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor | Ölçülmüş |

<a id="plt-01"></a>
### PLT-01 · Windows 11 + NVIDIA dışında grafik doğrulaması yok

- **Önem:** P1 · **Tür:** Statik + ölçülmüş · **Güven:** Yüksek
- **Konum:** [PLATFORM_SUPPORT.md:9](../../../PLATFORM_SUPPORT.md#L9)
- **Açıklama:** Windows 10, ARM64, AMD, Intel, macOS penceresi, çoklu monitör ve karma DPI hiç çalıştırılmamış. Proje belgesi bunu açıkça söylüyor.
- **Yeniden üretim:** Belge ve CI incelemesi.
- **Kanıt:** Bu denetim yalnızca WSLg Wayland'de varsayılan modun pencere açtığını ekledi.
- **Etkilenen:** Hepsi

<a id="plt-02"></a>
### PLT-02 · Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [.github/workflows/native.yml:34](../../../.github/workflows/native.yml#L34)
- **Açıklama:** Eksik çalışma zamanı kütüphanesi anlaşılır hata yerine panik üretiyor.
- **Yeniden üretim:** WSLg, `WAYLAND_DISPLAY=` ile hesap makinesi.
- **Kanıt:** Çıkış 101: "Library libxkbcommon-x11.so could not be loaded."
- **Etkilenen:** Linux X11

<a id="plt-03"></a>
### PLT-03 · WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor

- **Önem:** P3 · **Tür:** Ölçülmüş (neden hipotez) · **Güven:** Düşük
- **Konum:** [crates/desktop/src/host.rs:99](../../../crates/desktop/src/host.rs#L99)
- **Açıklama:** Varsayılan mod aynı oturumda çalışırken yazılım sunumu bağlantıyı düşürüyor.
- **Yeniden üretim:** WSL Ubuntu 24.04, `calculator --cpu`.
- **Kanıt:** "Io error: Broken pipe (os error 32)", çıkış 1. Tek ortamda, bir kez denendi.
- **Etkilenen:** Linux Wayland (yalnızca WSLg)

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **PLT-01:** Donanım yok, CI başsız.
- **PLT-02:** winit kütüphaneyi çalışma zamanında yüklüyor. Gereksinim belgede yok.
- **PLT-03:** Bilinmiyor. WSLg birleştiricisine özgü olabilir.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **PLT-01:** Önce Intel iGPU ve AMD'li Windows, sonra gerçek Linux ve macOS cihazı.
- **PLT-02:** Belgele, paket bağımlılığına ekle.
- **PLT-03:** Önce gerçek GNOME veya KDE oturumunda dene.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **PLT-01:** Güven.
- **PLT-02:** İlk çalıştırma deneyimi.
- **PLT-03:** Belirsiz.

## 11. Uygulama zorluğu

- **PLT-01:** Orta
- **PLT-02:** Düşük
- **PLT-03:** Orta

## 12. Değişiklik riskleri

- **PLT-01:** Yok.
- **PLT-02:** Yok.
- **PLT-03:** Yok.

## 13. Önceliklendirilmiş öneriler

1. **P1** PLT-01: Windows 11 + NVIDIA dışında grafik doğrulaması yok
2. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
3. **P2** PLT-02: Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor
4. **P3** PLT-03: WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor
5. **P3** [IDL-01](09-idle-and-power-efficiency.md#idl-01): Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Karma DPI, çoklu monitör, HDR.
- En düşük donanım gereksinimi. CPU modu bellek açısından çok düşük sistemlere uygun görünüyor, işlemci açısından denenmedi.

## 15. Genel değerlendirme

Kod taşınabilir görünüyor, ancak "destekleniyor" denebilecek tek hedef Windows 11 x64 + NVIDIA.
