# Uplech

Videoları YouTube'a kuyrukla yükleyen, klasörleri izleyip yeni videoları kendiliğinden yükleyen bir Windows uygulaması (Rust + GPUI).

0.3.0'a kadar adı YtUploader idi. Uplech ilk açılışta eski uygulamanın verilerini (paket klasörü ya da `%APPDATA%\YtUploader`), `%USERPROFILE%\.yt-uploader` yedeğini ve `YtUploader/google-oauth` girişini **kopyalar**; eskilerine dokunmaz. Kuyruktan yalnızca bitmiş videolar gelir ve klasör senkronu kapalı başlar, böylece iki uygulama kuruluyken aynı video iki kez yüklenmez.

GPUI (gpui-kit 1.1 / gpui 0.3) ile yazılmış YouTube video yükleme prototipi.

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

## Google Cloud kurulumu

1. https://console.cloud.google.com adresinde bir proje oluştur.
2. "APIs & Services > Library" bölümünden **YouTube Data API v3**'ü etkinleştir.
3. "OAuth consent screen" ayarını yap: User type "External", yayın durumu "Testing". "Test users" listesine kendi Google hesabını ekle.
4. "Credentials > Create credentials > OAuth client ID" adımında tür olarak **Desktop app** seç. JSON dosyasını indir.
5. Ayarlar > Google hesabı > OAuth istemcisi > "Seç…" ile dosyayı göster. Uygulama bir kopyasını veri klasörüne alır.

Not: Doğrulanmamış projelerden yüklenen videolar YouTube tarafından gizli (private) moda kilitlenebilir. Kilidi kaldırmak için Google'ın API denetiminden geçmek gerekir.

## Derleme

GPUI 0.3, Rust 1.97 veya üstünü ister; `rust-toolchain.toml` 1.100.1 sürümünü sabitler.
Proje klasörünün yolu uzunsa Windows'ta `LNK1104` hatası çıkar (MAX_PATH). Bu durumda derleme çıktısını kısa bir yola yönlendir:

```powershell
$env:CARGO_TARGET_DIR = "C:\t\uplech"
cargo run
```

## MSIX paketi

```powershell
.\packaging\build-msix.ps1 -Publisher "CN=Uplech Dev" -Thumbprint <sertifika parmak izi>
```

Release derler (statik CRT), `dist\Uplech_<sürüm>_x64.msix` üretir ve `signtool` ile imzalar. `-Publisher`, imza sertifikasının Subject değeriyle aynı olmalı. Kendinden imzalı sertifikayla imzalanan paketi kurmak için `dist\Uplech-Dev.cer` önce Yerel Bilgisayar > Güvenilen Kişiler deposuna eklenmeli (yönetici yetkisi ister). Mağaza ya da başka kullanıcılar için güvenilir bir kod imzalama sertifikası gerekir.

Paketten kurulan uygulamada `%APPDATA%` yazmaları Windows tarafından paketin kendi klasörüne yönlendirilir; veri klasörü yine `Uplech` adını taşır ama exe'den çalışan sürümle paylaşılmaz.

## Güvenlik

Kimlik Bilgisi Yöneticisi'ndeki `Uplech/google-oauth` kaydı, YouTube hesabına yükleme izni veren bir refresh token içerir; Ayarlar > "Çıkış yap" onu siler. `client_secret.json` ve `state.json` (yarım yüklemelerin oturum adreslerini içerir) dosyalarını paylaşma, git'e ekleme.

## Ayar yedeği ve güncellemeler

- Her kayıtta ayarlar `%USERPROFILE%\.uplech\preferences.json` dosyasına da yazılır (kuyruk hariç), `client_secret.json` de bir kez kopyalanır. MSIX kaldırılınca paket klasörü silinir; yeniden kurulumda durum dosyası yoksa ayarlar bu yedekten geri gelir.
- Güncellemeler GitHub `lechixy/uplech` sürümlerinden denetlenir (`src/update.rs`, `REPO`). Sürüme `.msix` eklenirse "İndir ve kur" onu indirip App Installer ile açar.
- Değişiklik notları `CHANGELOG.md` (İngilizce) ve `CHANGELOG.tr.md` dosyalarındadır; her sürüm için `## X.Y.Z — tarih` başlığı gerekir (test denetler).

## GitHub Actions ile sürüm

`.github/workflows/release.yml`, GitHub'da her yayınlanan sürümde (etiket `vX.Y.Z`, `Cargo.toml` sürümüyle aynı olmalı) testleri çalıştırır, MSIX'i derleyip imzalar ve `Uplech_X.Y.Z.0_x64.msix` ile `Uplech.cer` dosyalarını sürüme ekler. Sürüm notu boşsa `CHANGELOG.tr.md` ve `CHANGELOG.md` dosyalarındaki bölümle doldurulur. Actions sekmesinden bir etiket verilerek elle de çalıştırılabilir.

Gereken depo gizli değerleri: `MSIX_CERT_PFX_BASE64` (imza sertifikasının .pfx dosyası, base64) ve `MSIX_CERT_PASSWORD` (.pfx parolası). Paket yayıncısı sertifikanın Subject alanından alınır.
