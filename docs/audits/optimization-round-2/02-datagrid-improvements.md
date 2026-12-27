# 02 · DataGrid

## Başlangıç durumu

`Table` yalnızca görünen satırları çiziyordu, ama tek seçim vardı. Yatay kaydırma, sütun genişletme, düzenleme ve değişken satır yüksekliği yoktu. Seçim satır **konumuna** bağlıydı: sıralama başka satırı seçili gösteriyordu.

## Kök neden ve karar

Satırlar artık `RowKeys` ile bir **anahtarla** tanınıyor. Seçim, geçerli satır, açık düzenleyici, yükseklik ve ekrandaki kontroller anahtara bağlı. Sıralama, filtreleme ve silme bunları bozmuyor. Seçili anahtarlar aralık olarak tutuluyor: bir milyon satırda "tümünü seç" tek kayıt.

## Değişiklikler

Dosyalar: [table/](../../../crates/ui/src/table), örnek: [datagrid.rs](../../../crates/desktop/examples/datagrid.rs)

| Özellik | API |
|---|---|
| Çoklu seçim (Ctrl, Shift, klavye, onay kutuları) | `set_mode`, `set_checks`, `selected_keys`, `select_all` |
| Yatay kaydırma, sabit sütun | `Column::pinned`, `scroll_sideways`, `reveal_column` |
| Genişletme, çift tıkla sığdırma | `Column::resizable`, `fit_column` |
| Yerinde düzenleme | `Column::editable`, `edit`, `commit_edit`, `cancel_edit` |
| Kopyalama, sağ tık | `copy_text`, `context` |
| Satır yüksekliği | `set_height`, `set_heights` |
| Bildirimler | `TableChange`, `next_change` |
| Yalnızca değişeni doldurma | `show`, `refresh_row` |

Eski `draw` çalışmaya devam ediyor.

## Ölçümler

24 sütun, 1080p, çoklu seçim, p50 (`cpu-table-round2.csv` ve son koşu):

| İşlem | 100 | 10.000 | 1.000.000 |
|---|---:|---:|---:|
| Değişmeyen tablo | 2,4 µs | 2,4 µs | 2,5 µs |
| Bir satır kaydırma | 5,7 µs | 5,5 µs | 5,5 µs |
| Kaydırma + sahne | 72 µs | 72 µs | 72 µs |
| Yana kaydırma | 103 µs | 101 µs | 102 µs |
| Tümünü seçme | 2,9 µs | 22 µs | 1,9 ms |
| Seçim varken yeniden sıralama | 0,11 ms | 0,22 ms | 13,4 ms |
| Tablonun belleği | 0,12 MB | 0,16 MB | 4,1 MB |

Eski `draw` ile 8 sütunda aynı kaydırma 38 µs ve ~470 tahsis, yeni `show` ile 24 sütunda 5,5 µs ve 42 tahsis. Yükler aynı olmadığı için bu bir oran değil, büyüklük farkıdır. Tur 0 ve 1'de bu özellikler olmadığından karşılaştırma sütunu yok.

## Testler

`tests/table.rs` içinde 14 test (seçim, klavye, sıralama, 1M satır, sağdan sola, düzenleme, erişilebilirlik, hatalı girdiler), `random_tables_stay_consistent`: tabloyu kurallarının yalın bir modeliyle karşılaştırır, yalnızca hasarı boyar ve yeniden doldurmanın hiçbir pikseli değiştirmediğini denetler.

## Yan etkiler

- `VirtualList` satır kimliğini koruduğu için kaydırma 1,6 µs yerine 1,9–2,1 µs ve 5 fazla tahsis.
- "Tümünü seç" ve sıralama bir milyon satırda doğrusal. Sıralamanın kendisi uygulamada arka planda yapılmalı, örnek bunu gösteriyor.

## Kalanlar

Sütun sırasını sürükleyerek değiştirme, gruplama, çok satırlı başlık ve C arayüzünde tablo yok.
