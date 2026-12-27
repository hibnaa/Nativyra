# 21 · Framework karşılaştırması

**Puan: 58/100.** Kaydırma CPU'sunda en iyi, GPU modunda bellekte orta, özelliklerde geride.

## 1. Yönetici özeti

- Aynı makinede aynı içerik: başlık, düğme, metin alanı, 10.000 satır, 800×600.
- Nativyra, kaydırması doğrulanan 7 framework içinde en düşük kaydırma CPU'suna sahip (42 ms/sn, en yakın Qt 103).
- GPU modunda RAM'de egui ve Slint'in yaklaşık 2 katı, iced'in altında. CPU modunda yalnızca FLTK daha hafif.
- Özellik ve platform olgunluğunda Qt, WinUI, Avalonia, Electron ve Slint'in belirgin gerisinde.

## 2. Mevcut durum

Karşılaştırma yalnızca bu oturumun yerel ölçümlerini içerir. Dış kaynaklı benchmark kullanılmadı.

## 3. İncelenen sistemler ve dosyalar

- [Karşılaştırma kaynakları](benchmark-data/comparison/README.md), `external.py`, `ttff.py`, `scroll.py`

## 4. Test ve ölçüm yöntemi

- Başlangıç ve kapanış 8 tekrar, bellek ve boşta 3 tekrar (medyan), ilk doğru içerik 3 tekrar, kaydırma 1 koşu ve ekran görüntüsüyle hareket kanıtı.
- Her framework varsayılan arka ucuyla çalıştı: egui ve Slint OpenGL, iced ve Nativyra wgpu/Vulkan, Qt ve FLTK CPU. Bu yüzden fark yalnızca framework'e değil arka uca da aittir.
- iced'de satırlar gerçek widget, diğerlerinde sanal veya hafif liste. iced sonucu bu yüzden dezavantajlı.
- Tauri ve Electron süreç ağacı toplamıdır, paylaşılan sayfalar WS'de birden çok sayılır.
- `comparison-full.csv` ve `comparison-startup.csv` içindeki `content_ms`, tarama 100 ms sürdüğü için geçersizdir. Yerine `comparison-ttff.csv` kullanıldı.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Framework | Pencere ms | Doğru içerik ms | WS MiB | Özel MiB | GPU commit MiB | Boşta CPU ms/sn | Boşta geçiş/sn | 60 Hz kaydırma CPU ms/sn | Kapanış ms | Dağıtım MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| nativyra | 225 | 496 | 130 | 151 | 86 | 1,1 | 228 | 42 | 256 | 9,8 |
| nativyra-cpu | 37 | 114 | 20 | 6 | 0 | 0,0 | 0 | 46 | 68 | 9,8 (GPU'suz derleme 3,5) |
| egui | 206 | 449 | 57 | 52 | 19 | 0,0 | 0 | doğrulanamadı | 96 | 5,1 |
| iced | 712 | 950 | 190 | 212 | 99 | 1,1 | 228 | doğrulanamadı | 164 | 10,7 |
| slint | 231 | 464 | 65 | 58 | 27 | 0,0 | 0 | 166 | 98 | 15,8 |
| fltk | 23 | 258 | 18 | 3 | 0 | 0,0 | 0 | 130 | 17 | 0,7 |
| qt | 152 | 381 | 36 | 9 | 0 | 0,0 | 0 | 103 | 26 | 63 klasör |
| avalonia | 1 004 | 1 231 | 119 | 98 | 24 | 27,5 | 379 | 812 | 94 | 101 klasör |
| winui | 260 | 747 | 122 | 90 | 27 | 0,6 | 128 | doğrulanamadı | 77 | 215 klasör |
| tauri | 36 | 529 | 322 | 153 | 28 | 6,1 | 37 | 426 | 314 | 8,3 + WebView2 |
| electron | 192 | 575 | 297 | 152 | 21 | 1,2 | 74 | 512 | 145 | 326 klasör |

Nitel karşılaştırma (yazarın genel bilgisi, bu oturumda ölçülmedi):

| Alan | Nativyra | Qt | Slint | egui / iced | WinUI 3 / Avalonia | Tauri / Electron |
|---|---|---|---|---|---|---|
| Bileşen genişliği | Dar | Çok geniş | Orta | Orta | Geniş | Web ekosistemi |
| Yerleşim | Elle | Tam | Bildirimsel | Otomatik | Tam | CSS |
| Erişilebilirlik | Temel UIA | Olgun | Kısmi | Kısmi | Olgun | Tarayıcı düzeyi |
| Platform kanıtı | Windows 11 | Geniş | Geniş | Geniş | Windows / geniş | Geniş |

Ham veri: [comparison-full.csv](benchmark-data/raw/comparison-full.csv), [comparison-startup.csv](benchmark-data/raw/comparison-startup.csv), [comparison-ttff.csv](benchmark-data/raw/comparison-ttff.csv), [comparison-scroll.csv](benchmark-data/raw/comparison-scroll.csv).

## 6. Güçlü yönler

- Kaydırma verimliliği.
- CPU modunda 20 MiB WS, 0 boşta uyanma, 114 ms ilk içerik.
- Tek dosya dağıtım, tarayıcı gerekmiyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [MEM-01](02-memory-management.md#mem-01) | P2 | GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor | Ölçülmüş |
| [STA-01](07-startup-and-shutdown.md#sta-01) | P2 | GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu | Ölçülmüş |
| [FEA-01](10-feature-audit.md#fea-01) | P1 | Çoklu pencere, sistem iletişim kutuları ve tepsi yok | Statik |

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 11. Uygulama zorluğu

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 12. Değişiklik riskleri

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 13. Önceliklendirilmiş öneriler

1. **P1** [FEA-01](10-feature-audit.md#fea-01): Çoklu pencere, sistem iletişim kutuları ve tepsi yok
2. **P2** [MEM-01](02-memory-management.md#mem-01): GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor
3. **P2** [STA-01](07-startup-and-shutdown.md#sta-01): GPU başlangıcının neredeyse tamamı Vulkan örneği ve swapchain kurulumu

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- egui, iced ve WinUI'de iletilen tekerlek olayıyla içerik hareket etmedi. Kaydırma değerleri bu yüzden verilmedi.
- Eşit koşullu girdi gecikmesi ve büyük ağaç karşılaştırması yapılmadı.
- Tek makine, tek GPU.

## 15. Genel değerlendirme

Nativyra bugün verimli bir liste/tablo motoru olarak rekabetçi. Genel framework olarak rekabetçi olması için özellik genişliği, yerleşim ve platform kanıtı gerekiyor. Hiçbir rakibe karşı genel üstünlük iddiası desteklenmiyor.
