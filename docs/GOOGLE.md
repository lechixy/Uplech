# Uplech'in Google projesi

Yayınlanan Uplech tek bir Google projesi kullanır. Kullanıcı yalnızca Google hesabıyla giriş yapar; anahtar oluşturması gerekmez. Bu düzen iki sorunu çözer: Microsoft'un test ekibi uygulamayı deneyebilir ve YouTube'un "her API istemcisi için tam olarak bir proje" kuralına (III.D.1.c) uyulur.

Bilgiler 27 Aralık 2026'da Google'ın belgelerinden alındı; kaynaklar sayfanın sonunda. Adımları sırayla yap. İstemci dosyasını depoya koyma, kimseyle paylaşma.

## 1. Proje

1. [Google Cloud Console](https://console.cloud.google.com)'da Uplech'e ait projeyi seç. Bugüne kadar kullandığın proje yalnızca Uplech içinse onu kullan; başka uygulamalarla ortaksa yeni bir proje oluştur.
2. [YouTube Data API v3](https://console.cloud.google.com/apis/library/youtube.googleapis.com) etkin olmalı.
3. **IAM** sayfasında projenin sahibi olarak kendi hesabın görünmeli. Google inceleme sorularını bu hesaplara ve iletişim adresine gönderir.

## 2. Site ve alan adı

Google, uygulamayı anlatan herkese açık bir ana sayfa ve **aynı alan adında** bir gizlilik politikası ister. Alan adının sahibi olduğunu da kanıtlaman gerekir. `github.com` bu yüzden olmaz.

1. Site `site/` klasöründe hazır. Netlify'da `uplech.netlify.app` adıyla yayınla. Ad doluysa aşağıdaki adresleri de değiştir.
2. [Search Console](https://search.google.com/search-console)'da **URL prefix** türünde `https://uplech.netlify.app/` mülkünü ekle. Google Cloud projesinin sahibi olan hesabı kullan.
3. **HTML tag** yöntemini seç, `content="…"` içindeki kodu `site/build.py` dosyasındaki `SEARCH_CONSOLE` değerine yaz, siteyi yeniden yayınla ve **Verify** de. Bu kod gizli değildir. Doğrulamadan sonra da sayfada kalmalı.

## 3. Marka bilgileri

[Branding](https://console.cloud.google.com/auth/branding) sayfası:

| Alan | Değer |
| --- | --- |
| App name | `Uplech` |
| User support email | Kendi adresin. İzin ekranında kullanıcılara görünür; istersen önce ayrı bir adres aç. |
| App logo | `site/logo-120.png` |
| Application home page | `https://uplech.netlify.app/` |
| Privacy policy | `https://uplech.netlify.app/privacy.html` |
| Terms of service | Boş bırakılabilir |
| Authorized domains | `uplech.netlify.app` |
| Developer contact | Düzenli baktığın bir adres |

**Verify Branding** de, sonuç olumlu olunca **Publish branding** ile yayınla. Olumlu sonuç 7 gün geçerli; o süre içinde yayınlamazsan yeniden denetlenir.

## 4. İzinler ve yayın durumu

1. [Data Access](https://console.cloud.google.com/auth/scopes) sayfasında **Add or remove scopes** ile şu üçünü ekle. Listedekiler uygulamanın istedikleriyle birebir aynı olmalı, yoksa uyarı kalkmaz.

   ```text
   https://www.googleapis.com/auth/youtube.upload
   https://www.googleapis.com/auth/youtube.readonly
   https://www.googleapis.com/auth/youtube.force-ssl
   ```

2. [Audience](https://console.cloud.google.com/auth/audience) sayfasında kitle **External** olsun, **Publish app** ile durumu **In production** yap. Böylece test kullanıcısı eklemek gerekmez ve giriş 7 günde bir sona ermez.

Doğrulama bitene kadar herkes giriş yapabilir ama "doğrulanmamış uygulama" uyarısı görür ve toplam yeni kullanıcı sayısı 100 ile sınırlıdır. Doğrulamadan önce geniş duyuru yapma.

## 5. İstemci

1. [Clients](https://console.cloud.google.com/auth/clients) sayfasında **Create client › Desktop app** seç, JSON dosyasını indir ve depo dışında sakla, örneğin `Documents\uplech-client.json`.
2. Kullanmadığın eski istemcileri sil. Bilgisayarında kurulu eski Uplech onlardan birini kullanıyorsa önce yeni sürüme geç.
3. GitHub sürümleri için secret olarak ekle:

   ```powershell
   Get-Content "$env:USERPROFILE\Documents\uplech-client.json" -Raw | gh secret set GOOGLE_OAUTH_CLIENT_JSON --repo lechixy/Uplech
   ```

4. Store paketinde aynı dosyayı `-OAuthClient` ile ver, bkz. [MICROSOFT-STORE.md](MICROSOFT-STORE.md).

İstemci bilgisi `.exe` içinden çıkarılabilir. Google masaüstü uygulamalarını buna göre tanımlıyor: bu tür istemciler gizli bilgi saklayamaz, giriş güvenliğini kullanıcının tarayıcısındaki onay ve PKCE sağlar. Yasak olan, bilgiyi açık kaynak projeye koymaktır. Biri istemciyi kötüye kullanırsa Clients sayfasından yenisini oluşturup yeni sürüm yayınla.

## 6. Doğrulama başvurusu

[Verification Center](https://console.cloud.google.com/auth/verification)'dan başvur. Google bu incelemenin 10 güne kadar sürebileceğini yazıyor; soru sorarlarsa uzar, e-postalarını izle.

**İzin gerekçeleri** (İngilizce, olduğu gibi yapıştır):

`youtube.upload`

```text
Uplech is a Windows desktop app that uploads the user's own videos to their own YouTube channel. This scope is used for videos.insert when the user adds a video to the queue or places one in a folder they chose to watch, and for thumbnails.set when they choose a custom thumbnail. Uploading is the core feature of the app.
```

`youtube.readonly`

```text
After an upload the app calls videos.list for that video to show YouTube's processing progress and to notify the user when it is ready. processingDetails is visible only to the video's owner, so public access is not sufficient. The app also calls playlists.list with mine=true so the user can choose one of their playlists for a video. youtube.upload does not permit these reads.
```

`youtube.force-ssl`

```text
Used only when the user asks for it on a video: playlistItems.insert adds the uploaded video to the playlist they chose, and captions.insert uploads the caption file they chose. captions.insert accepts no narrower scope than youtube.force-ssl. The app does not edit or delete existing videos, comments, or ratings.
```

**Tanıtım videosu:** ekranı kaydet, YouTube'a **liste dışı** yükle ve bağlantısını ver. Uygulama ve Google sayfaları İngilizce olsun. 5. adımdaki istemciyle derlenmiş uygulamayı kullan. Sırayla göster:

1. Uplech'i aç, bir video ekle; başlık, oynatma listesi, küçük resim ve altyazı seç, **Add to queue** de.
2. Tarayıcıda açılan izin ekranı. Uygulama adı **Uplech** okunmalı; adres çubuğuna tıkla ki içindeki `client_id` görünsün. İzinleri onayla.
3. Yüklemenin bitmesi ve "processing" durumunun ilerlemesi (`youtube.upload`, `youtube.readonly`).
4. Oynatma listesi seçimi ve YouTube Studio'da videonun o listede, altyazısıyla görünmesi (`youtube.force-ssl`).
5. **Settings › Sign out** ile iznin geri alınması.

Aynı videoyu Microsoft Store'un sertifikasyon notunda da kullanabilirsin.

## 7. Günlük yükleme hakkı

Hak artık bütün kullanıcılar arasında paylaşılıyor: varsayılan olarak **günde toplam 100 yükleme**, diğer işlemler için 10.000 birim. Dolunca Uplech kullanıcıya bunu söyler.

Artırmak için [Audit and Quota Extension Form](https://support.google.com/youtube/contact/yt_api_form)'u doldur. YouTube önce uygulamanın kurallara uyduğunu denetler. Kullanıcı sayısı artmadan başvur; [Quotas](https://console.cloud.google.com/apis/api/youtube.googleapis.com/quotas) sayfasından kullanımı izle. Hakkı artırmak için ikinci bir proje açma, politika bunu yasaklıyor.

## Kaynaklar

- [Sensitive scope verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification) ve [brand verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/brand-verification)
- [Unverified apps](https://support.google.com/cloud/answer/7454865) ve [Manage app audience](https://support.google.com/cloud/answer/15549945)
- [OAuth 2.0 for desktop apps](https://developers.google.com/identity/protocols/oauth2/native-app)
- [YouTube API Developer Policies](https://developers.google.com/youtube/terms/developer-policies) (III.D.1)
- [Quota and Compliance Audits](https://developers.google.com/youtube/v3/guides/quota_and_compliance_audits)
