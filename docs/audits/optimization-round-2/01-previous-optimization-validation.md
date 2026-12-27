# 01 · Önceki optimizasyonların doğrulanması

## Yöntem

Tur 0 ve tur 1 kendi commit'lerinden derlendi ve tur 2 ile dönüşümlü çalıştırıldı. Ham veriler `benchmark-data/final/`.

## Sonuç: 1. turun kazançları duruyor

| Kazanç | Tur 0 | Tur 1 | Tur 2 | Durum |
|---|---:|---:|---:|---|
| 1600 farklı etiket | 23.586 µs | 266 µs | 212 µs | İyileşti |
| 10.000 kontrolde işaretçi | 189 µs | 21,1 µs | 21,2 µs | Korundu |
| 10.000 kontrolü tek tek silme | 2.209 ms | 0,82 ms | 0,91 ms | Korundu, +%10 |
| 100.000 kontrolde liste kaydırma | 1.031 µs | 1,6 µs | 1,9 µs | Korundu, +%19 |
| 1080p yarı saydam ekran | 14,4 ms | 1,15 ms | 1,10 ms | Korundu |
| 512 karakterlik alan | 142 µs | 3,2 µs | 2,6 µs | İyileşti |
| Kaydırmada yükleme, Vulkan | 1,02 MB/kare | 5,9 KB/kare | 5,9 KB/kare | Korundu |
| DX12 kaydırma | 212 kare/s | 241 kare/s | 241 kare/s | Korundu |
| VRAM, DX12 1080p | 78,3 MiB | 65,7 MiB | 65,7 MiB | Korundu |

## 1. tur raporunda düzeltilmesi gereken noktalar

- **Simge durumundaki pencere GPU belleğini bırakmıyordu.** Rapor bunu doğru yazmıştı. Bu turda giderildi.
- **GPU'dan CPU'ya geri dönüş ekranda çalışmıyordu.** Testler belleğe çizilen pikselleri doğruluyordu, ekrandakini değil. Ekran pikseli okuyan testle bulundu ve düzeltildi.
- **Metin boyamanın hızı her programda geçerli değildi.** Ölçülen program vektörleştirilmiş, pencereli programlar vektörleştirilmemişti.

## Asılsız çıkan şüphe

İlk ölçümlerde 1. turun pencere boyutlandırmayı yavaşlattığı görünüyordu. Dönüşümlü ölçümde tur 0 117, tur 1 ve 2 126 kare/s. Fark ölçüm gürültüsüydü, kod değiştirilmedi.

## Doğrulanmayanlar

1. turun dört pencereli bellek ölçümü ve 162/107 saniyelik temiz derleme bu turda tekrarlanmadı.
