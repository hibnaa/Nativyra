# 16 · Proje şablonları

Başlangıçta yeni uygulama için kopyalanacak bir şey yoktu. Şimdi [templates/](../../../templates) altında sekiz tam program var:

`minimal`, `desktop`, `multi-window`, `data-grid`, `big-data`, `themed`, `custom-widget`, `background`

```powershell
python tools/new_app.py data-grid ../my-app
```

## Kararlar

- Şablonlar workspace üyesi. CI onları her değişiklikte derler ve lint eder, eskiyemezler.
- `default-members` yalnızca `crates/*`, yani sıradan `cargo build` yavaşlamadı.

## Doğrulama

Sekizi de açıldı ve 0 koduyla kapandı. Kopyalanan bir proje depo dışında derlendi. Boyut ve bellek değerleri [22](22-real-world-benchmarks.md) içinde.

## Karşılaşılan sorun

Bağımlılık denetimi, şablonlarda lisans alanı olmadığı için durdu. Alan eklendi, `new_app.py` kopyada bunu kaldırıyor.
