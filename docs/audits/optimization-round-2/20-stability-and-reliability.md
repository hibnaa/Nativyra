# 20 · Kararlılık

| Denetim | Sonuç |
|---|---|
| Otomatik testler | 260 geçti, 0 hata |
| GPU testleri | Vulkan, DX12 ve GL'de 13'er test geçti |
| Aygıt kaybı ve 30 geçiş | Vulkan ve DX12'de geçti |
| Pencere senaryoları | 16 program, hepsi 0 koduyla kapandı |
| GPU dayanıklılık, 120 s | İki arka uçta VRAM sabit, özel bellek Vulkan +2,8 MB (5. saniyeden sona), DX12 −10 MB |
| 60 Hz animasyon, 2 dk | Üç çizim yolunda handle ve iş parçacığı artmadı |
| 6 bırakma + 60 hızlı gizleme | Çökme yok. Tur başına 7 handle (Vulkan), 2–3 (DX12) |
| Bağımlılık denetimi | CI'da geçti |

## Rastgele (özellik) testleri

`random.rs` dört test: kontroller, sıra modeli, tablo ve artımlı boyama. Hata tohumunu bildirir ve aynı tohum aynı işlemleri tekrarlar.

## Bulunan ve düzeltilen hatalar

- GPU'dan CPU'ya geçişte donuk pencere.
- Benchmark'ın Linux ve macOS'ta derlenmemesi.
- Inspector kapanınca kalan pikseller.

## Yapılmayanlar

- Kapsama yönlendirmeli fuzzing (`cargo fuzz`) ve sanitizer yok. Rastgele testler bunların yerini tam tutmaz.
- Miri bu dalda çalışmadı.
- Saatler süren koşu yapılmadı: en uzunu 2 dakika. 1. turdan önce birer saatlik koşular geçmişti.
