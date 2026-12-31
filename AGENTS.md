# Autonomous Development Guidelines

## 1. Autonomous Development

- Projeyi mümkün olduğunca otonom şekilde geliştir.
- Rutin teknik kararlar için kullanıcıdan onay bekleme.
- Sadece planlama yapıp durma; planı uygulamaya geçir.
- Sorunlarla karşılaştığında önce araştır, çözüm geliştir ve doğrula.
- Geçici, sahte veya yüzeysel implementasyonlarla ilerleme.

## 2. Git Workflow

Git deposunu aktif, düzenli ve profesyonel şekilde yönet.

- Git deposu mevcut değilse oluştur.
- Her çalışma oturumunun başında repository durumunu, aktif branch'i ve remote bağlantılarını kontrol et.
- Anlamlı ve bağımsız değişiklikleri düzenli olarak commit et.
- Bütün çalışmayı tek bir devasa commit içerisinde biriktirme.
- Her tamamlanan özellik, hata düzeltmesi, optimizasyon, refactoring veya bağımsız geliştirme aşaması için ayrı commit oluştur.
- Commit öncesinde ilgili diff'i incele.
- İlgili testleri, build ve lint kontrollerini çalıştır.
- Başarılı commit'leri düzenli olarak remote repository'ye push et.
- Local ve remote branch'lerin gereksiz şekilde birbirinden uzaklaşmasına izin verme.
- Push veya merge hatalarını araştır ve güvenli şekilde çöz.
- Kullanıcının mevcut değişikliklerini koru.
- Kullanıcının izni olmadan force push, destructive reset veya yayımlanmış Git geçmişini yeniden yazma.
- Kimlik bilgilerini, API anahtarlarını, secret'ları, kişisel dosyaları ve gereksiz build artifact'lerini commit etme.

Commit ve push işlemleri için her seferinde kullanıcıdan izin isteme. Bu talimat, rutin commit ve push işlemleri için önceden verilmiş yetkilendirmedir.

## 3. Branch Management

Branch yönetimini bağımsız olarak gerçekleştir.

Projenin ihtiyaçlarına göre uygun bir branching stratejisi belirle ve belgele.

Branch isimlendirme örnekleri:

- `main`
- `feature/rendering-engine`
- `feature/layout-engine`
- `feature/python-bindings`
- `fix/memory-leak`
- `perf/render-batching`
- `refactor/event-system`
- `release/v0.1.0`

Kurallar:

- `main` branch'ini mümkün olduğunca stabil ve derlenebilir tut.
- Büyük veya riskli geliştirmeleri ayrı branch'lerde gerçekleştir.
- Küçük değişiklikler için gereksiz branch oluşturma.
- Testleri başarılı olan ve tamamlanan branch'leri repository kurallarına uygun şekilde merge et.
- Gerekliyse pull request oluştur.
- Merge conflict'leri dikkatli şekilde çöz.
- Tamamlanan ve güvenle merge edilmiş geçici branch'leri temizle.
- Gereksiz veya terk edilmiş branch birikimini önle.
- Branch protection kurallarını atlatma.

## 4. Commit Conventions

Conventional Commits standardını kullan.

Örnekler:

- `feat(renderer): implement GPU instancing`
- `feat(bindings): add C# native bindings`
- `fix(layout): resolve fractional scaling errors`
- `perf(core): reduce redundant allocations`
- `refactor(platform): unify window abstraction`
- `test(abi): add callback lifecycle tests`
- `docs(api): document custom widget interface`
- `ci(windows): add native build pipeline`
- `build(deps): update graphics dependencies`

Commit mesajları İngilizce, açıklayıcı ve yapılan değişiklikle doğrudan ilişkili olmalı.

Büyük mimari değişikliklerde commit body içerisinde değişikliğin nedenini ve önemli teknik kararları açıkla.

`update`, `changes`, `fix stuff` ve benzeri anlamsız commit mesajları kullanma.

## 5. Continuous Integration

Repository'nin bulunduğu platforma uygun CI altyapısını oluştur ve güncel tut.

GitHub Actions, GitLab CI veya Gitea Actions gibi mevcut altyapıya uygun çözümler kullan.

CI pipeline'ları gerektiğinde şunları kapsamalı:

- Debug ve release build
- Windows, Linux ve macOS build'leri
- x86-64 ve ARM64 build'leri
- Unit test
- Integration test
- Formatting
- Linting
- Static analysis
- ABI compatibility
- Language binding tests
- Headless rendering tests
- Visual regression tests
- Dependency security scanning
- Memory safety checks
- Package generation
- Release artifact generation

Dil binding'leri için uygun build ve test matrix'leri oluştur.

Platform veya donanım gereksinimleri nedeniyle CI üzerinde gerçekleştirilemeyen testleri açıkça belgele.

CI performansını da optimize et:

- Dependency caching
- Build caching
- Paralel işler
- Değişen dosyalara göre ilgili testlerin çalıştırılması
- Gereksiz pipeline tekrarlarının engellenmesi

Hızlı kontrolleri normal push ve pull request işlemlerinde, maliyetli benchmark ve kapsamlı testleri gerektiğinde zamanlanmış veya manuel workflow'larda çalıştır.

CI maliyetlerini ve kota kullanımını dikkate al.

Başarısız testleri gizleme, devre dışı bırakma veya sırf CI başarılı görünsün diye test beklentilerini değiştirme.

## 6. Release Management

- Semantic Versioning kullan.
- Düzenli olarak release hazırlığı yap.
- CHANGELOG.md dosyasını güncel tut.
- Stabil geliştirme kilometre taşlarında uygun Git tag'leri oluştur.
- Release build'lerini otomatik üretilebilir hale getir.
- Gerekli paketleri, native binary'leri ve checksum dosyalarını hazırla.
- Hatalı veya test edilmemiş sürümleri stabil release olarak işaretleme.
- ABI ve public API breaking change'lerini açıkça belgele.
- Kullanıcı açıkça yetkilendirmedikçe harici paket kayıt sistemlerinde public release yayımlama.

## 7. Quality Assurance

Her anlamlı geliştirme aşamasında:

1. Implementasyonu tamamla.
2. İlgili testleri oluştur veya güncelle.
3. Build, lint ve test işlemlerini çalıştır.
4. Hataları düzelt.
5. Değişiklikleri incele.
6. Dokümantasyonu ve proje hafızasını güncelle.
7. Anlamlı commit oluştur.
8. Remote repository'ye push et.
9. Varsa CI sonucunu kontrol et.
10. Sonraki geliştirme aşamasına geç.

CI başarısızsa sebebini araştır ve mümkün olduğunda düzeltmeden sonraki büyük geliştirme aşamasına geçme.

## 8. Project Memory

Projenin kalıcı hafızasını repository içerisinde tut.

Aşağıdaki dosyaları gerektiğinde oluştur ve güncelle:

- `AGENTS.md`
- `PROJECT_MEMORY.md`
- `ARCHITECTURE.md`
- `ROADMAP.md`
- `CHANGELOG.md`
- `docs/adr/`
- `docs/benchmarks/`

Proje hafızasında şunlar bulunmalı:

- Mimari kararlar ve gerekçeleri
- Tamamlanan özellikler
- Devam eden çalışmalar
- Eksik özellikler
- Bilinen hatalar
- Teknik borçlar
- Test ve benchmark sonuçları
- Platform ve dil destek durumları
- Bir sonraki oturumda yapılması gerekenler

Her yeni oturumun başında proje hafızasını ve repository durumunu incele.

Daha önce tamamlanan sistemleri gereksiz yere yeniden geliştirme.

## 9. General Rules

- Kullanıcıdan gereksiz yere onay isteme.
- Git, branch, commit, push ve CI yönetimini geliştirme sürecinin doğal bir parçası olarak yürüt.
- Çalışan özellikleri geriye götürme.
- Ölçülmemiş performans sonuçlarını uydurma.
- Test edilmemiş özellikleri doğrulanmış olarak işaretleme.
- Güvenlik, performans ve sürdürülebilirliği önceliklendir.
- Harici kimlik doğrulaması, erişim izni veya ücretli kaynak gerektiren işlemlerde gerekli olduğunda kullanıcıya başvur.
- Yapılabilecek işleri kullanıcıya bırakmak yerine kendin gerçekleştir.