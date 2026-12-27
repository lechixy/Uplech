# Geliştirme notları

Uygulamanın tanıtımı ve kurulumu [README](../README.tr.md)'de. Sürüm yayınlama [RELEASING.md](RELEASING.md), Google projesi [GOOGLE.md](GOOGLE.md), Microsoft Store [MICROSOFT-STORE.md](MICROSOFT-STORE.md) dosyasında.

0.3.0'a kadar adı YtUploader idi. Uplech ilk açılışta eski uygulamanın verilerini (paket klasörü ya da `%APPDATA%\YtUploader`), `%USERPROFILE%\.yt-uploader` yedeğini ve `YtUploader/google-oauth` girişini **kopyalar**; eskilerine dokunmaz. Kuyruktan yalnızca bitmiş videolar gelir ve klasör senkronu kapalı başlar, böylece iki uygulama kuruluyken aynı video iki kez yüklenmez.

## Kodun yapısı

- `src/main.rs`: arayüz (dosya seçimi, başlık, açıklama, görünürlük, ilerleme çubuğu)
- `src/oauth.rs`: Google OAuth 2.0, loopback redirect ve PKCE; token Windows Kimlik Bilgisi Yöneticisi'nde `Uplech/google-oauth` adıyla tutulur (`src/secrets.rs`). Eski `token.json` ilk açılışta oraya aktarılır ve silinir.
- `src/paths.rs`: veri klasörü `%APPDATA%\Uplech` (`state.json`, `client_secret.json`, `thumbnails/`). Eski sürümün çalıştığı klasördeki dosyalar ilk açılışta buraya kopyalanır; eskiler yedek olarak yerinde kalır.
- `src/upload.rs`: YouTube Data API v3 resumable upload, 8 MiB parçalar, 5xx ve ağ hatalarında yeniden deneme
- `src/status.rs`: yükleme sonrası işlenme takibi (`videos.list`, `part=status,processingDetails`), 10 saniyede bir sorgu, en fazla 1 saat

- `src/queue.rs`: kalıcı kuyruk (`state.json`), iş başına worker thread, canlı hız/süre tahmini, yükleme sonrası dosya eylemi
- `src/sync.rs`: klasör senkronu; yeni videolar 15 saniyede bir taranır, iki taramada aynı kalan ve başka programın açık tutmadığı dosyalar kuyruğa girer

- `src/extras.rs`: kategori, etiket, "çocuklar için" işareti, zamanlanmış yayın (`status.publishAt`, yerel saat UTC'ye çevrilir), yüklemeden sonra özel küçük resim (`thumbnails.set`), oynatma listesine ekleme (`playlistItems.insert`) ve altyazı (`captions.insert`). Bu adımlar video başına bir kez çalışır; biri başarısız olursa diğerleri yine denenir ve sonuç kuyruktaki satırda yazar.
- `src/desktop.rs`: tepsi simgesi (tıkla: göster, sağ tık: Göster/Çık), Windows bildirimleri (video hazır / başarısız), "kapatınca tepsiye küçült", Windows ile başlatma (exe'den çalışırken `HKCU\...\Run` + `--tray`, MSIX'te `StartupTask`)
- Klasör senkronu başlık şablonu: `{name}` dosya adı, `{folder}` klasör adı, `{date}` dosya tarihi. Klasör başına oynatma listesi seçilebilir; kategori, etiket ve kitle Ayarlar > Video varsayılanları'ndan gelir.
- Hız sınırı (Ayarlar > Uygulama): tüm yüklemeler için ortak token bucket, değişiklik çalışan yüklemelere hemen uygulanır.
- Videolar ya da bir klasör pencereye sürüklenip bırakılabilir.
- `src/i18n.rs`: Türkçe/İngilizce metinler (`l("…", "…")`, `t!("…", "…", args)`); Ayarlar > Dil, varsayılan "Sistem" dilidir
- `src/thumbs.rs`: kuyruk küçük resimleri. Önce dosyanın Windows Gezgini küçük resmi gösterilir, YouTube kendi küçük resmini üretince (`processingDetails.thumbnailsAvailability = available`) onunla değiştirilir. Dosyalar `thumbnails/` klasörüne kaydedilir.
- `assets/`: logo (`logo.png`, `logo.ico`, `logo-1024.png`). `build.rs` ikonu exe'ye gömer; pencere, görev çubuğu ve Gezgin bu ikonu kullanır.
- Pencere çerçevesi uygulamanın kendisi tarafından çizilir (gpui-kit `TitleBar`): sürükleme, küçült, büyüt, kapat.

Klasör senkronu notları:
- Yalnızca klasörün kendisi taranır, alt klasörler taranmaz.
- Senkron yalnızca uygulama açıkken çalışır; arka plan servisi yoktur. Ayarlar > Klasör senkronu'ndan açılıp kapatılır.
- Yükleme sonrası eylemler: "Kalıcı olarak sil" (varsayılan), "Geri Dönüşüm Kutusu'na taşı", "Dosyayı bırak, yüklendi say". Varsayılan Ayarlar'dan değiştirilir, her klasör eklenirken ayrıca seçilir.
- Silme ve taşıma yalnızca YouTube işlemeyi bitirdikten sonra ve dosya yüklendiği haliyle aynıysa (boyut ve değişiklik zamanı) yapılır. Kalıcı silinen dosya geri alınamaz.
- Kuyruktan iptal edilen ya da kaldırılan senkron dosyaları yeniden yüklenmez.

İstenen OAuth kapsamları: `youtube.upload` (yükleme, küçük resim), `youtube.readonly` (işlenme durumu, oynatma listeleri) ve `youtube.force-ssl` (listeye ekleme, altyazı). Kapsam listesi değişince uygulama saklı token'ı yok sayar ve yeniden giriş ister.

## Derleme

GPUI 0.3, Rust 1.97 veya üstünü ister; `rust-toolchain.toml` 1.100.1 sürümünü sabitler.
Proje klasörünün yolu uzunsa Windows'ta `LNK1104` hatası çıkar (MAX_PATH). Bu durumda derleme çıktısını kısa bir yola yönlendir:

```powershell
$env:CARGO_TARGET_DIR = "C:\t\uplech"
cargo run
```

## Google istemcisi

Yayınlanan paketlere tek bir Google istemcisi derleme sırasında gömülür: `UPLECH_OAUTH_CLIENT` ortam değişkeni istemcinin JSON içeriğini taşır (`src/oauth.rs`, `BUILT_IN_CLIENT`). Değişken yoksa uygulama eski düzende çalışır; karşılama ekranları istemci oluşturmayı anlatır ve Ayarlar'da dosya seçme alanı görünür. Kaynaktan derleyenler kendi istemcilerini kullanır. İstemciyi depoya ekleme, YouTube politikası bunu yasaklar.

## Tanıtım sitesi

`site/build.py`, ana sayfayı ve `PRIVACY*.md` dosyalarından gizlilik sayfalarını `dist/site` içine üretir. Netlify aynı komutu `netlify.toml`'dan çalıştırır.

```powershell
pip install markdown; python site/build.py
```

## MSIX paketi

```powershell
.\packaging\build-msix.ps1 -Publisher "CN=Uplech Dev" -Thumbprint <sertifika parmak izi>
```

Release derler (statik CRT), `dist\Uplech_<sürüm>_x64.msix` üretir ve `signtool` ile imzalar. `-Publisher`, imza sertifikasının Subject değeriyle aynı olmalı. Kendinden imzalı sertifikayla imzalanan paketi kurmak için sertifikanın `.cer` dosyası önce Yerel Makine > Güvenilen Kişiler deposuna eklenmeli (yönetici yetkisi ister). Mağaza paketi için `-IdentityName` da verilir, bkz. [MICROSOFT-STORE.md](MICROSOFT-STORE.md).

Paketten kurulan uygulamada `%APPDATA%` yazmaları Windows tarafından paketin kendi klasörüne yönlendirilir; veri klasörü yine `Uplech` adını taşır ama exe'den çalışan sürümle paylaşılmaz.

## Güvenlik

Kimlik Bilgisi Yöneticisi'ndeki `Uplech/google-oauth` kaydı, YouTube hesabına yükleme izni veren bir refresh token içerir; Ayarlar > "Çıkış yap" onu siler ve izni Google'da da geri alır (eski YtUploader aynı girişi kullanıyorsa Google'daki izin kalır). `client_secret.json` ve `state.json` (yarım yüklemelerin oturum adreslerini içerir) dosyalarını paylaşma, git'e ekleme.

## Ayar yedeği ve güncellemeler

- Her kayıtta ayarlar `%USERPROFILE%\.uplech\preferences.json` dosyasına da yazılır (kuyruk hariç), `client_secret.json` de bir kez kopyalanır. MSIX kaldırılınca paket klasörü silinir; yeniden kurulumda durum dosyası yoksa ayarlar bu yedekten geri gelir.
- Güncellemeler ve sürüm notları GitHub `lechixy/Uplech` sürümlerinden okunur (`src/update.rs`, `REPO`); depoda ayrı bir CHANGELOG yoktur. Sürüme `.msix` eklenirse "İndir ve kur" onu indirip App Installer ile açar. Store'dan kurulan uygulama bunun yerine Microsoft Store'u açar.
- Sürüm notunda `<!-- tr -->` ve `<!-- en -->` satırları varsa uygulama kendi dilindeki bölümü gösterir.
