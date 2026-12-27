# Microsoft Store'da yayınlama

Bilgiler 27 Aralık 2026'da Microsoft ve Google'ın resmî belgelerinden derlendi; kaynaklar sayfanın sonunda. Partner Center'daki adlar değişmiş olabilir.

Hazır olanlar:

| Ne | Nerede |
| --- | --- |
| Türkçe mağaza metinleri, ekran görüntüleri, tanıtım videosu | [store/tr](../store/tr) |
| İngilizce mağaza metinleri, ekran görüntüleri, tanıtım videosu | [store/en](../store/en) |
| Logo ve tanıtım görselleri | [store/images](../store/images) |
| Gizlilik politikası | [PRIVACY.md](../PRIVACY.md), [PRIVACY.tr.md](../PRIVACY.tr.md) |
| Store paketi | `packaging/build-msix.ps1 -IdentityName …` |

## Önce Google tarafı

[GOOGLE.md](GOOGLE.md) dosyasındaki adımları bitirmeden başvurma. Paket, senin Google istemcin gömülü olarak derlenir; böylece test eden kişi bir proje kurmadan Google hesabıyla giriş yapar. Google doğrulaması tamamlanmadan başvurursan test eden kişi "doğrulanmamış uygulama" uyarısı görür.

## 1. Geliştirici hesabı

1. <https://storedeveloper.microsoft.com> adresinden başla. Ücretsiz kayıt akışı buradan açılıyor; Partner Center'dan doğrudan girersen eski akış gelir.
2. **Individual developer** seç. İş ya da okul hesabı kabul edilmez, kişisel Microsoft hesabı gerekir. Bireysel hesap sonradan şirkete çevrilemez. Uygulamayı ticari faaliyetinin parçası olarak dağıtacaksan Microsoft şirket hesabını öneriyor.
3. Kimliğin ve bir selfie ile doğrulamayı tamamla.
4. Yayıncı adı olarak mağazada görünecek adı seç, örneğin `lechixy`.

## 2. Yeni ürün

1. [Partner Center › Apps and games](https://partner.microsoft.com/dashboard/apps-and-games/overview) sayfasında **New product › MSIX or PWA app** seç. *EXE or MSI app* seçme: o türde paketi kendin barındırır ve güvenilir bir sertifikayla kendin imzalarsın. MSIX'i Microsoft barındırır, imzalar ve günceller.
2. `Uplech` yaz, **Check availability**, ardından **Reserve product name**. Ad üç ay boyunca sana ayrılır.
3. **Product management › Product identity** sayfasını aç. Üç değeri not al:
   - `Package/Identity/Name`
   - `Package/Identity/Publisher`
   - `Package/Properties/PublisherDisplayName`

## 3. Paket

Değerleri olduğu gibi yaz. `-Thumbprint` verme, Store paketi kendisi imzalar.

```powershell
.\packaging\build-msix.ps1 -IdentityName "IDENTITY_NAME" -Publisher "CN=PUBLISHER" -PublisherDisplayName "PUBLISHER_DISPLAY_NAME" -OAuthClient "$env:USERPROFILE\Documents\uplech-client.json"
```

Sonuç: `dist\Uplech_1.0.0.0_x64_Store.msix`. Yüklediğin her yeni paketin sürümü öncekinden büyük olmalı; dördüncü hane Store'a ayrılmıştır ve 0 kalır.

Yüklemeden önce Windows App Certification Kit ile denetle. İmzasız paket kurulamadığından denetimi GitHub için imzaladığın paketle yap; içerik aynıdır, yalnızca kimlik farklıdır. Başlat menüsünden **Windows App Cert Kit** aç, **Validate Store App**'i seç ve paketi göster.

Store'dan kurulan Uplech, GitHub'dan kurulandan ayrı bir uygulamadır. Kendini Store üzerinden günceller; uygulama bunu algılar ve GitHub paketini kurmayı önermez. İki sürümü aynı anda kurulu tutma: aynı klasörü izlerlerse aynı videoyu iki kez yüklerler. Geçiş yaparken önce GitHub sürümünü kaldır. Ayarlar `%USERPROFILE%\.uplech` yedeğinden geri gelir.

## 4. Başvuru

Uygulama sayfasında **Start submission** de ve bölümleri doldur.

**Pricing and availability**
- Markets: hepsi. Visibility: Public. Base price: Free.
- Schedule: hazır olunca kendin yayınlamak istersen varsayılanı bırak, aşağıdaki *Publishing hold* seçeneğini kullan.

**Properties**
- Category: Photo & video.
- Kişisel bilgiye erişim sorusu: **Yes**.
- Privacy policy URL: `https://github.com/lechixy/Uplech/blob/main/PRIVACY.md`. Masaüstü uygulamalarında her zaman zorunlu. Adres, dosya `main`'e girince çalışır.
- Website: `https://github.com/lechixy/Uplech`
- Support contact: `https://github.com/lechixy/Uplech/issues`
- System requirements: klavye ve fare. Özel donanım gerekmiyor.

**Age ratings**
- IARC anketinde kategori olarak yardımcı program/üretkenlik grubunu seç.
- Şiddet, cinsellik, kumar, uyuşturucu ve uygulama içi satın alma yok; konum paylaşılmıyor.
- Kullanıcı içeriği paylaşımı sorulursa **evet** de: uygulama, kullanıcının kendi videosunu YouTube'a yükler.
- Yanıtlar doğru olmalı; yayıncı adın ve e-postan IARC ile paylaşılır.

**Packages**
- `Uplech_1.0.0.0_x64_Store.msix` dosyasını yükle. Device family olarak yalnızca Windows 10/11 Desktop işaretli olsun.

**Store listings**
- Paket Türkçe ve İngilizce olduğundan iki dil de listede çıkar. Metinleri ayrı ayrı gir: [Türkçe](../store/tr/listing.md), [İngilizce](../store/en/listing.md).
- Ekran görüntüleri, kendi dilinin klasöründeki 1'den 5'e numaralı PNG dosyaları (1440×900; en az 1366×768 gerekir, 10 taneye kadar).

| Alan | Dosya | Zorunlu mu |
| --- | --- | --- |
| Desktop screenshots | `store/<dil>/1-queue.png` … `5-welcome.png` | En az 1; en az 4 öneriliyor |
| 1:1 App tile icon (300×300) | `store/images/tile-300x300.png` | Şiddetle öneriliyor |
| 16:9 Super hero art (1920×1080) | `store/images/hero-1920x1080.png` | Öneriliyor; üzerinde yazı olmamalı |
| 1:1 Box art (1080×1080) | `store/images/box-art-1080x1080.png` | Oyunlar için, isteğe bağlı |
| 2:3 Poster art (720×1080) | `store/images/poster-720x1080.png` | Oyunlar için, isteğe bağlı |
| Trailer (1920×1080 MP4) | `store/<dil>/trailer.mp4` | İsteğe bağlı |
| Trailer thumbnail (1920×1080) | `store/<dil>/trailer-thumbnail.png` | Trailer eklersen zorunlu |

**Submission options**
- Publishing hold: ilk yayında **Don't publish this submission until I select Publish now** seçeneği denetimi sende tutar.
- Restricted capabilities, `runFullTrust` için gerekçe:

  > Uplech is a packaged Win32 desktop application written in Rust and needs runFullTrust to run as a full-trust process. It uses standard desktop APIs to watch folders chosen by the user, read the video files in them, delete or recycle a file after its upload if the user selected that action, store the Google sign-in in Windows Credential Manager, receive the OAuth redirect on a loopback address, and show a notification area icon. It does not request elevation and installs no services or drivers.

- Notes for certification. Köşeli parantezli yerleri doldur:

  > Uplech uploads the user's own videos to their own YouTube channel through the YouTube Data API. No setup is needed: add a video, and the browser opens for the Google sign-in.
  >
  > Test account: [Google address] / [password]. It has a YouTube channel and is used only for this test. You can also use any Google account that has a YouTube channel.
  >
  > Steps: press Skip on the welcome screen, choose a short video on the Upload page, press "Add to queue", sign in to Google in the browser, and return to the app. The video uploads as Private. The status changes to "processing" and then to ready, and a notification appears.
  >
  > Folder sync: on the Folders page add an empty test folder and copy a video into it. The file is deleted after the upload only while "Delete permanently" is selected for that folder.
  >
  > If Google asks for extra verification because of the new location, this video shows a complete upload: [unlisted YouTube link]

  Test hesabını yalnızca bu iş için aç, YouTube kanalını oluştur ve iki adımlı doğrulamayı kapalı bırak. Kendi hesabını yazma. Bilgileri depoya değil, yalnızca Partner Center'daki bu alana gir. Google yeni bir konumdan girişte yine de ek doğrulama isteyebilir; video bağlantısı bu yüzden gerekli.

Bölümler tamamlanınca **Submit for certification** de. Red gelirse nedeni sertifikasyon raporunda yazar; düzeltip yeni bir başvuru oluşturursun.

## 5. Yayından sonra

1. README'lerdeki **Kurulum** bölümüne Store düğmesini ekle. Bağlantı **Product identity** sayfasındaki Store ID ile oluşur: `https://apps.microsoft.com/detail/STORE_ID`.
2. Karşılama ekranının son sayfası Store'da değerlendirme yazmaktan söz ediyor ama düğmesi yok. `ms-windows-store://review/?ProductId=STORE_ID` bağlantısıyla `src/onboarding.rs` içine eklenebilir.
3. Güncellemede: `Cargo.toml` sürümünü artır, GitHub sürümünü yayınla, Store paketini üret, yeni başvuru aç ve **What's new in this version** alanını doldur (en fazla 1500 karakter).

## Denetim listesi

- [ ] `PRIVACY.md` adresi tarayıcıda gizli pencerede açılıyor
- [ ] Paketteki kimlik değerleri Product identity ile birebir aynı
- [ ] Temiz bir Windows'ta kurulum, ilk açılış ve kaldırma denendi
- [ ] Windows App Certification Kit geçti
- [ ] Klavyeyle ve ekran okuyucuyla temel adımlar denendi
- [ ] Ekran görüntüleri yayınlanan sürümle aynı
- [ ] Google doğrulaması tamamlandı, "doğrulanmamış uygulama" uyarısı çıkmıyor
- [ ] Sertifikasyon notuna test hesabı ve video bağlantısı eklendi

## Kaynaklar

- [Store readiness checklist](https://learn.microsoft.com/en-us/windows/apps/publish/store-readiness-checklist)
- [Geliştirici hesabı ve ücret](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account)
- [Ad ayırma](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/reserve-your-apps-name)
- [Ekran görüntüleri ve görseller](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images)
- [Mağaza metinleri](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info)
- [Submission options ve sertifikasyon notları](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/manage-submission-options)
- [Age ratings](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/age-ratings)
- [Microsoft Store Policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) (10.1.3 arama terimleri, 10.2.4 bağımlılık bildirimi, 10.5.1 gizlilik)
- [YouTube API Geliştirici Politikaları](https://developers.google.com/youtube/terms/developer-policies) ve [marka kuralları](https://developers.google.com/youtube/terms/branding-guidelines)
- [YouTube Data API değişiklik geçmişi](https://developers.google.com/youtube/v3/revision_history): doğrulanmamış projelerden yüklenen videoların gizliye kilitlenmesi 2 Kasım 2026'da kaldırıldı
