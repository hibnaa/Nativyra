# 15 · Kararlılık ve güvenilirlik

**Puan: 66/100.** Çökme, sızıntı veya kilitlenme bulunmadı. İçerik sınırı aygıt hatası sayılıyor.

## 1. Yönetici özeti

- Hiçbir denemede çökme, kilitlenme veya sızıntı görülmedi. Çökmeler yalnızca Linux ortam eksiklerinde çıktı.
- Kurtarma gerçek aygıt yok etmede çalışıyor, içerik sınırında yanlış tepki veriyor.
- Kullanıcı verisini koruyacak kapanış kancası yok.

## 2. Mevcut durum

- GPU başlatılamazsa CPU'ya geçiş, sunum hatasında bir yeni aygıt denemesi, sonra CPU.
- `Worker` paniği yakalanıp raporlanıyor. UI geri çağrısı paniği süreci kapatıyor.

## 3. İncelenen sistemler ve dosyalar

- `crates/desktop/src/{host,worker}.rs`, `crates/render/src/gpu.rs`, `crates/ffi/src/ui.rs`

## 4. Test ve ölçüm yöntemi

- 25 aç/kapa, 30 küçült/geri yükle, 100 s kaydırma, iki arka uçta 100 s atlas soak, geçersiz `WGPU_BACKEND`, panik, fuzz.
- Düşük RAM ve VRAM zorlaması bilinçli olarak yapılmadı: çalışan masaüstünü riske atardı.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

```text
open_close,25,failures 0 close p50/max 119 182
two_instances [131.6, 131.7] [85.8, 85.8]
minimize_restore_30x 130.4 -> 132.6 85.8 -> 86.2 alive True
callback_panic (repeat run, first attempt had a harness argument error) exit 101  | thread 'main' panicked at src\bin\app.rs:61:35: | application callback panic
```

Donanım testleri: `hardware_readback` ve `hardware_recovery` DX12 ve Vulkan'da geçti. `windows_calculator.py`, `windows_lines.py`, Python ve .NET bağ testleri geçti.

Ham veri: [stress-app.txt](benchmark-data/raw/stress-app.txt), [hardware-tests.txt](benchmark-data/raw/hardware-tests.txt), [project-native-tests.txt](benchmark-data/raw/project-native-tests.txt), [soak-dx12.csv](benchmark-data/raw/soak-dx12.csv), [soak-vulkan.csv](benchmark-data/raw/soak-vulkan.csv), [longrun.csv](benchmark-data/raw/longrun.csv).

## 6. Güçlü yönler

- 7.200 fuzz karesinde ve 4.000 rastgele metinde panik yok.
- 25 aç/kapanın hepsi 0 ile çıktı.
- Kaybolan aygıtı üç kez üst üste kurtardı.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [STB-01](#stb-01) | P3 | Pano hataları sessizce yutuluyor | Statik |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [REN-01](05-rendering-architecture.md#ren-01) | P2 | `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor | Ölçülmüş |
| [STA-02](07-startup-and-shutdown.md#sta-02) | P1 | Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor | Statik |
| [RST-01](12-rust-performance-and-safety.md#rst-01) | P3 | Uygulama geri çağrısındaki panik süreci sonlandırıyor | Ölçülmüş |
| [RST-02](12-rust-performance-and-safety.md#rst-02) | P3 | FFI, panikten sonra bağlamı bozuk işaretlemiyor | Statik |
| [PLT-02](17-platform-compatibility.md#plt-02) | P2 | Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor | Ölçülmüş |
| [PLT-03](17-platform-compatibility.md#plt-03) | P3 | WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor | Ölçülmüş (neden hipotez) |

<a id="stb-01"></a>
### STB-01 · Pano hataları sessizce yutuluyor

- **Önem:** P3 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:252](../../../crates/desktop/src/host.rs#L252)
- **Açıklama:** Pano açılamazsa kopyala ve yapıştır hiçbir şey yapmıyor.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** Uygulamaya bildirim yolu yok.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **STB-01:** Hata `ok()` ile atılıyor.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **STB-01:** Kopyalama sonucunu uygulamaya bildir.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **STB-01:** Tanılama.

## 11. Uygulama zorluğu

- **STB-01:** Düşük

## 12. Değişiklik riskleri

- **STB-01:** Düşük.

## 13. Önceliklendirilmiş öneriler

1. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
2. **P1** [STA-02](07-startup-and-shutdown.md#sta-02): Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor
3. **P2** [REN-01](05-rendering-architecture.md#ren-01): `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor
4. **P2** [PLT-02](17-platform-compatibility.md#plt-02): Linux X11'de `libxkbcommon-x11` yoksa uygulama panikle kapanıyor
5. **P3** STB-01: Pano hataları sessizce yutuluyor
6. **P3** [RST-01](12-rust-performance-and-safety.md#rst-01): Uygulama geri çağrısındaki panik süreci sonlandırıyor
7. **P3** [RST-02](12-rust-performance-and-safety.md#rst-02): FFI, panikten sonra bağlamı bozuk işaretlemiyor
8. **P3** [PLT-03](17-platform-compatibility.md#plt-03): WSLg Wayland'de CPU modu `Broken pipe` ile kapanıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Sürücü sıfırlama (TDR), fiziksel uyku, monitör çıkarma.
- Saatler süren sunumlu çalışma.

## 15. Genel değerlendirme

Doğrulanan yol sağlam. En önemli kararlılık işi GPU-02 ve STA-02.
