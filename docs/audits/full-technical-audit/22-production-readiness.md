# 22 · Üretime hazırlık

**Puan: 28/100.** Geliştirme önizlemesi. Ürün için kullanıma hazır değil.

## 1. Yönetici özeti

- Üretim için hazır değil. Proje de kendini geliştirme önizlemesi olarak tanımlıyor.
- İç kullanımda, tek platformda, tablo ağırlıklı küçük araçlar için riskleri bilinerek kullanılabilir.

## 2. Mevcut durum

- Sürüm 0.1.0-dev.1, `publish = false`, etiket yok, ABI v1 önizleme.
- Yerel Windows ZIP üretici SHA-256 ile var.

## 3. İncelenen sistemler ve dosyalar

- `Cargo.toml`, `CHANGELOG.md`, `docs/PACKAGING.md`, `SECURITY.md`, `ABI.md`, `tools/package_windows.py`

## 4. Test ve ölçüm yöntemi

- Belge ve betik incelemesi, ikili içe aktarma listesi, `cargo audit`, genel GitHub API'sinden CI durumu (bu commit için başarılı elle koşu).

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Ölçüt | Durum |
|---|---|
| Sürüm derlemesi | Var, profil ayarı yok |
| İkili boyutu | 9,8 MB (GPU), 3,5 MB (CPU), FFI DLL 2,4 MB |
| Çalışma zamanı bağımlılığı | VCRUNTIME140.dll, evrensel CRT, GPU sürücüsü (yoksa CPU modu) |
| İmza ve kurulum | Yok |
| API kararlılığı | Taahhüt yok |
| CI | 3 işletim sistemi, GPU yok |
| Güvenlik bildirimi | Belgeli, bilinen açık yok |
| Lisans | Apache-2.0, bağımlılık metinleri toplanmıyor |

## 6. Güçlü yönler

- Belgeler sınırlamaları gizlemiyor.
- Paketleme betiği yeniden açıp test ediyor.
- ABI başlığı ve durum kodları sürümlü.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [PRD-01](#prd-01) | P1 | Dağıtım zinciri tamamlanmamış | Statik + ölçülmüş |
| [STA-02](07-startup-and-shutdown.md#sta-02) | P1 | Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor | Statik |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [PLT-01](17-platform-compatibility.md#plt-01) | P1 | Windows 11 + NVIDIA dışında grafik doğrulaması yok | Statik + ölçülmüş |
| [ACC-03](18-accessibility-and-ux.md#acc-03) | P1 | Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok | Statik |
| [FEA-01](10-feature-audit.md#fea-01) | P1 | Çoklu pencere, sistem iletişim kutuları ve tepsi yok | Statik |
| [FEA-03](10-feature-audit.md#fea-03) | P1 | Metin düzenleme tek satır ve 512 baytla sınırlı | Statik |
| [LAY-01](06-layout-and-components.md#lay-01) | P1 | Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | Statik |
| [TST-01](20-testing-and-quality-assurance.md#tst-01) | P2 | En riskli kod en az test edilen kod | Ölçülmüş |
| [DEP-01](14-dependency-audit.md#dep-01) | P2 | Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok | Ölçülmüş |

<a id="prd-01"></a>
### PRD-01 · Dağıtım zinciri tamamlanmamış

- **Önem:** P1 · **Tür:** Statik + ölçülmüş · **Güven:** Yüksek
- **Konum:** [docs/PACKAGING.md:15](../../../docs/PACKAGING.md#L15), [SECURITY.md:11](../../../SECURITY.md#L11)
- **Açıklama:** İmza, kurulum paketi, lisans metinleri, yayımlanmış crate ve kararlı API yok. İkili VC++ çalışma zamanına (`VCRUNTIME140.dll`) bağlı, belgede geçmiyor.
- **Yeniden üretim:** İkili içe aktarma incelemesi ve belgeler.
- **Kanıt:** `publish = false`. Etiket veya sürüm yok.
- **Etkilenen:** Dağıtım

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **PRD-01:** Sürüm öncesi aşama (0.1.0-dev.1).

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **PRD-01:** Lisans metni üretimi, `crt-static` değerlendirmesi, SemVer politikası.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **PRD-01:** Ürün kullanımı.

## 11. Uygulama zorluğu

- **PRD-01:** Orta

## 12. Değişiklik riskleri

- **PRD-01:** `crt-static` FFI DLL davranışını etkiler.

## 13. Önceliklendirilmiş öneriler

1. **P1** PRD-01: Dağıtım zinciri tamamlanmamış
2. **P1** [STA-02](07-startup-and-shutdown.md#sta-02): Uygulama pencere kapanmasını veya oturum sonunu engelleyemiyor
3. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
4. **P1** [PLT-01](17-platform-compatibility.md#plt-01): Windows 11 + NVIDIA dışında grafik doğrulaması yok
5. **P1** [ACC-03](18-accessibility-and-ux.md#acc-03): Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok
6. **P1** [FEA-01](10-feature-audit.md#fea-01): Çoklu pencere, sistem iletişim kutuları ve tepsi yok
7. **P1** [FEA-03](10-feature-audit.md#fea-03): Metin düzenleme tek satır ve 512 baytla sınırlı
8. **P1** [LAY-01](06-layout-and-components.md#lay-01): Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor
9. **P2** [TST-01](20-testing-and-quality-assurance.md#tst-01): En riskli kod en az test edilen kod
10. **P2** [DEP-01](14-dependency-audit.md#dep-01): Beş geçişli bağımlılık bakımsız ilan edilmiş, CI'da denetim yok

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Temiz bir Windows kurulumunda çalıştırma denenmedi.

## 15. Genel değerlendirme

Engeller: kapanış kancası, içerik sınırında CPU'ya düşüş, platform kanıtı, erişilebilir metin düzenleme, eksik temel özellikler ve dağıtım zinciri.
