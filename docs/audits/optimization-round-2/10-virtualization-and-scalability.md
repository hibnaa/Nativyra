# 10 · Sanallaştırma ve ölçeklenme

## Ölçümler (p50)

| Öğe sayısı | Tablo, satır kaydırma | Tablo belleği | Liste kaydırma¹ | İşaretçi hareketi | Sahne² |
|---:|---:|---:|---:|---:|---:|
| 100 | 5,7 µs | 0,12 MB | – | 0,2 µs | 6,0 µs |
| 1.000 | 5,5 µs | 0,13 MB | 2,1 µs | 2,1 µs | 19,6 µs |
| 10.000 | 5,5 µs | 0,16 MB | 1,8 µs | 21 µs | 156 µs |
| 100.000 | 5,5 µs | 0,52 MB | 1,9 µs | 211 µs | 1,53 ms |
| 1.000.000 | 5,5 µs | 4,1 MB | – | – | – |

¹ Pencerede bu kadar başka kontrol varken. ² Çoğu ekran dışında, sanallaştırılmamış kontroller.

Eski `draw` yolu 100 milyon satırda da sabit: 38 µs.

## Değişiklikler

- Sütunlar da sanal: yalnızca ekrandaki sütunlar dolduruluyor.
- Değişken satır yükseklikleri yalnızca farklı satırları saklıyor. Kaydırma bir milyon satırda 8,4 µs (sabit yükseklikte 5,5 µs).
- `RowKeys` konumdan anahtara ve geri geçişi satır başına yaklaşık 4 bayt ile yapıyor.

## Sınırlar

- İşaretçi hareketi ve sahne, **sanallaştırılmamış** kontrol sayısıyla doğrusal. 10.000'in üzerinde kontrol yerine tablo veya liste önerilir.
- Bir milyon satırı yeniden sıralarken seçimi taşımak 13,4 ms, yani 240 Hz'de üç kare. Yalnızca seçim ve sıralama değişiminde.
