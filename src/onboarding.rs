//! The welcome screens shown once, on a first install: what Uplech is for,
//! a few settings, and a send-off. Builds without a built-in Google client
//! also explain how to create one, split into three short pages.

use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Mission,
    GoogleProject,
    GoogleConsent,
    GoogleClient,
    Settings,
    Ready,
}

/// Pages in order with their step numbers. Google's setup is 2a, 2b and 2c.
fn pages() -> &'static [(Page, &'static str)] {
    if oauth::has_built_in_client() {
        &[(Page::Mission, "1"), (Page::Settings, "2"), (Page::Ready, "3")]
    } else {
        &[
            (Page::Mission, "1"),
            (Page::GoogleProject, "2a"),
            (Page::GoogleConsent, "2b"),
            (Page::GoogleClient, "2c"),
            (Page::Settings, "3"),
            (Page::Ready, "4"),
        ]
    }
}

const CONSOLE_NEW_PROJECT: &str = "https://console.cloud.google.com/projectcreate";
const CONSOLE_YOUTUBE_API: &str = "https://console.cloud.google.com/apis/library/youtube.googleapis.com";
const CONSOLE_AUTH: &str = "https://console.cloud.google.com/auth/overview";
const CONSOLE_AUDIENCE: &str = "https://console.cloud.google.com/auth/audience";
const CONSOLE_CLIENTS: &str = "https://console.cloud.google.com/auth/clients";

impl UploaderApp {
    pub(crate) fn onboarding(&self, cx: &mut Context<Self>) -> AnyElement {
        let pages = pages();
        let step = self.onboarding_step.min(pages.len() - 1);
        let (page, number) = pages[step];
        let (title, lead, body) = match page {
            Page::Mission => (
                l("Uplech'e hoş geldin", "Welcome to Uplech"),
                l(
                    "Videolarını YouTube'a yüklemek, sekme sekme beklemekten ibaret olmamalı.",
                    "Getting your videos onto YouTube shouldn't mean watching a browser tab.",
                ),
                self.mission(cx),
            ),
            Page::GoogleProject => (
                l("Google anahtarın: proje ve API", "Your Google key: project and API"),
                l(
                    "Uplech, senin adına yükleme yapabilmek için kendi Google anahtarını kullanır. Ücretsiz ve yaklaşık 5 dakika sürer; üç kısa adımda gidelim.",
                    "Uplech uploads on your behalf with your own Google key. It is free and takes about 5 minutes; let's do it in three short steps.",
                ),
                self.google_project(cx),
            ),
            Page::GoogleConsent => (
                l("İzin ekranı ve test kullanıcısı", "Consent screen and test user"),
                l(
                    "Google, uygulamaya kimin giriş yapabileceğini bilmek ister. Burada yalnızca sen olacaksın.",
                    "Google wants to know who may sign in to the app. Here, that is only you.",
                ),
                self.google_consent(cx),
            ),
            Page::GoogleClient => (
                l("İstemciyi oluştur ve dosyayı seç", "Create the client and choose the file"),
                l(
                    "Son adım: bir masaüstü istemcisi oluştur, JSON dosyasını indir ve buradan seç.",
                    "Last step: create a desktop client, download its JSON file and choose it here.",
                ),
                self.google_client(cx),
            ),
            Page::Settings => (
                l("Kendine göre ayarla", "Make it yours"),
                l("Bunların hepsini sonra Ayarlar'dan değiştirebilirsin.", "You can change all of this later in Settings."),
                self.quick_settings(cx),
            ),
            Page::Ready => (
                l("Hazırsın!", "You're ready!"),
                l("Umarız Uplech'i keyifle kullanırsın.", "We hope you enjoy Uplech."),
                self.ready(cx),
            ),
        };

        let theme = cx.theme();
        let header = v_flex()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.primary)
                    .child(t!("ADIM {} / {}", "STEP {} OF {}", number, pages[pages.len() - 1].1)),
            )
            .child(div().text_2xl().font_weight(FontWeight::BOLD).child(title))
            .child(div().text_color(theme.muted_foreground).child(lead));
        // Each screen slides in from the side it comes from.
        let dx = if self.onboarding_forward { 28. } else { -28. };
        let content = motion::enter(
            v_flex().gap_6().child(header).child(body),
            SharedString::from(format!("onboarding-{step}")),
            380,
            0.0,
            dx,
            0.,
            cx,
        );

        let last = step == pages.len() - 1;
        let footer = h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(self.step_dots(step, cx))
            .child(div().flex_1())
            .when(!last, |row| {
                row.child(
                    Button::new("onb-skip")
                        .label(l("Atla", "Skip"))
                        .ghost()
                        .tooltip(l("Kurulumu sonra Ayarlar'dan yapabilirsin", "You can finish setup later in Settings"))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.finish_onboarding(cx))),
                )
            })
            .when(step > 0, |row| {
                row.child(
                    Button::new("onb-back")
                        .label(l("Geri", "Back"))
                        .icon(IconName::ChevronLeft)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.onboarding_go(-1, cx))),
                )
            })
            .child(if last {
                Button::new("onb-finish")
                    .primary()
                    .label(l("Başlayalım", "Let's go"))
                    .icon(app_icon("sparkles"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.finish_onboarding(cx)))
            } else {
                // 2c can be left for later: without the file, Settings asks again.
                let label = if page == Page::GoogleClient && self.client.is_none() {
                    l("Sonra yaparım", "I'll do it later")
                } else {
                    l("İleri", "Next")
                };
                Button::new("onb-next")
                    .primary()
                    .label(label)
                    .icon(IconName::ChevronRight)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.onboarding_go(1, cx)))
            });

        v_flex()
            .id("onboarding")
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(680.))
                    .flex_1()
                    .gap_6()
                    .py_4()
                    .child(div().flex_1().child(content))
                    .child(footer),
            )
            .into_any_element()
    }

    fn onboarding_go(&mut self, by: isize, cx: &mut Context<Self>) {
        self.onboarding_forward = by > 0;
        self.onboarding_step = self.onboarding_step.saturating_add_signed(by).min(pages().len() - 1);
        cx.notify();
    }

    fn finish_onboarding(&mut self, cx: &mut Context<Self>) {
        self.onboarding_done = true;
        self.persist();
        cx.notify();
    }

    fn step_dots(&self, step: usize, cx: &App) -> Div {
        let theme = cx.theme();
        h_flex().gap_1p5().items_center().children((0..pages().len()).map(|i| {
            let current = i == step;
            div()
                .h(px(8.))
                .w(px(if current { 22. } else { 8. }))
                .rounded_full()
                .bg(if i <= step { theme.primary } else { theme.border })
        }))
    }

    fn mission(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let point = |i: usize, icon: &'static str, title: &'static str, text: &'static str, cx: &App| {
            let theme = cx.theme();
            motion::enter(
                h_flex()
                    .gap_3()
                    .items_start()
                    .p_3()
                    .rounded(theme.radius_lg)
                    .bg(theme.secondary)
                    .child(
                        div()
                            .p_2()
                            .rounded(theme.radius)
                            .bg(theme.primary.opacity(0.12))
                            .child(Icon::new(app_icon(icon)).text_color(theme.primary)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(div().text_sm().text_color(theme.muted_foreground).child(text)),
                    ),
                SharedString::from(format!("mission-{i}")),
                600,
                0.15 + 0.15 * i as f32,
                0.,
                12.,
                cx,
            )
        };
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .child(img(ImageSource::Image(self.logo.clone())).flex_shrink_0().size(px(56.)))
                    .child(div().flex_1().min_w_0().text_color(theme.foreground).child(l(
                        "Uplech videolarını sıraya alır, aynı anda yükler, yarıda kalanı kaldığı yerden sürdürür ve YouTube işlemeyi bitirene kadar takip eder. Sen işine dön.",
                        "Uplech queues your videos, uploads several at once, resumes what was cut off and follows them until YouTube finishes processing. You get back to work.",
                    ))),
            )
            .child(point(
                0,
                "layers",
                l("Sıra ve eşzamanlı yükleme", "Queue and parallel uploads"),
                l("Kalan süre ve işlenme durumu canlı güncellenir.", "Time left and processing status update live."),
                cx,
            ))
            .child(point(
                1,
                "folder-sync",
                l("Klasör senkronu", "Folder sync"),
                l("İzlenen klasöre düşen her video kendiliğinden yüklenir.", "Every video dropped into a watched folder uploads by itself."),
                cx,
            ))
            .child(point(
                2,
                "key-round",
                l("Arada sunucu yok", "No server in between"),
                l(
                    "Videoların doğrudan senin bilgisayarından YouTube'a gider. Şifreni yalnızca Google'ın sayfasına yazarsın.",
                    "Your videos go straight from your computer to YouTube. You type your password only on Google's page.",
                ),
                cx,
            ))
            .child(
                v_flex()
                    .items_center()
                    .child(div().text_xs().text_center().text_color(theme.muted_foreground).child(l(
                        "Devam ederek gizlilik politikasını ve YouTube Hizmet Şartları'nı kabul edersin.",
                        "By continuing you agree to the privacy policy and to be bound by the YouTube Terms of Service.",
                    )))
                    .child(legal_links("onboarding", cx)),
            )
            .into_any_element()
    }

    /// One numbered instruction, with an optional button that opens a page.
    fn instruction(
        &self,
        n: usize,
        text: &'static str,
        link: Option<(&'static str, &'static str)>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let row = h_flex()
            .gap_3()
            .items_start()
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(24.))
                    .rounded_full()
                    .bg(theme.primary.opacity(0.14))
                    .text_color(theme.primary)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(n.to_string()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(div().text_sm().child(text))
                    .children(link.map(|(label, url)| {
                        h_flex().child(
                            Button::new(SharedString::from(format!("onb-link-{n}-{url}")))
                                .label(label)
                                .icon(app_icon("external-link"))
                                .small()
                                .outline()
                                .on_click(move |_, _, cx| cx.open_url(url)),
                        )
                    })),
            );
        motion::enter(row, SharedString::from(format!("instruction-{n}-{text}")), 520, 0.1 + 0.12 * n as f32, 0., 10., cx)
    }

    fn tip(&self, icon: &'static str, text: &'static str, cx: &App) -> Div {
        let theme = cx.theme();
        h_flex()
            .gap_2()
            .items_start()
            .p_3()
            .rounded(theme.radius_lg)
            .bg(theme.info.opacity(0.10))
            .border_1()
            .border_color(theme.info.opacity(0.35))
            .child(Icon::new(app_icon(icon)).small().text_color(theme.info))
            .child(div().flex_1().min_w_0().text_sm().text_color(theme.foreground).child(text))
    }

    fn google_project(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_4()
            .child(self.instruction(
                1,
                l(
                    "Google Cloud Console'da yeni bir proje oluştur. Adı önemli değil, örneğin \"Uplech\". Google hesabınla giriş yapman istenebilir.",
                    "Create a new project in Google Cloud Console. The name doesn't matter, \"Uplech\" for example. You may be asked to sign in with your Google account.",
                ),
                Some((l("Yeni proje oluştur", "Create a project"), CONSOLE_NEW_PROJECT)),
                cx,
            ))
            .child(self.instruction(
                2,
                l(
                    "Üstteki proje seçicide yeni projenin seçili olduğundan emin ol, sonra YouTube Data API v3 sayfasında \"Etkinleştir\"e bas.",
                    "Make sure the new project is selected at the top, then press \"Enable\" on the YouTube Data API v3 page.",
                ),
                Some((l("YouTube Data API v3'ü aç", "Open YouTube Data API v3"), CONSOLE_YOUTUBE_API)),
                cx,
            ))
            .child(self.tip(
                "info",
                l(
                    "Kart bilgisi ya da ödeme gerekmez. Günlük ücretsiz kota, günde onlarca video yüklemeye yeter.",
                    "No card or payment is needed. The free daily quota covers dozens of uploads a day.",
                ),
                cx,
            ))
            .into_any_element()
    }

    fn google_consent(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_4()
            .child(self.instruction(
                1,
                l(
                    "Google Auth Platform'u aç ve \"Başlayın\"a bas. Uygulama adı (ör. Uplech) ve destek e-postası olarak kendi adresini yaz.",
                    "Open Google Auth Platform and press \"Get started\". Enter an app name (e.g. Uplech) and your own address as the support email.",
                ),
                Some((l("Google Auth Platform'u aç", "Open Google Auth Platform"), CONSOLE_AUTH)),
                cx,
            ))
            .child(self.instruction(
                2,
                l(
                    "Kitle (Audience) olarak \"Harici\"yi (External) seç, iletişim e-postanı yaz, şartları onayla ve oluştur.",
                    "Choose \"External\" as the audience, enter your contact email, accept the terms and create.",
                ),
                None,
                cx,
            ))
            .child(self.instruction(
                3,
                l(
                    "Kitle sayfasında \"Test kullanıcıları\" altına, videoları yükleyeceğin YouTube kanalının Gmail adresini ekle.",
                    "On the Audience page, under \"Test users\", add the Gmail address of the YouTube channel you'll upload to.",
                ),
                Some((l("Kitle sayfasını aç", "Open the Audience page"), CONSOLE_AUDIENCE)),
                cx,
            ))
            .child(self.tip(
                "info",
                l(
                    "Uygulamayı yayınlaman gerekmez; \"Test\" durumunda kalabilir. Google bu durumda girişi birkaç günde bir yenilemeni isteyebilir, Uplech tarayıcıyı kendisi açar.",
                    "You don't need to publish the app; it can stay in \"Testing\". Google may then ask you to sign in again every few days; Uplech opens the browser for you.",
                ),
                cx,
            ))
            .into_any_element()
    }

    fn google_client(&self, cx: &mut Context<Self>) -> AnyElement {
        let secret = self.client.as_ref().and_then(|c| c.file()).map(file_name);
        let picked = secret.is_some();
        v_flex()
            .gap_4()
            .child(self.instruction(
                1,
                l(
                    "İstemciler (Clients) sayfasında \"İstemci oluştur\"a bas. Uygulama türü olarak \"Masaüstü uygulaması\"nı (Desktop app) seç ve oluştur.",
                    "On the Clients page press \"Create client\". Choose \"Desktop app\" as the application type and create it.",
                ),
                Some((l("İstemciler sayfasını aç", "Open the Clients page"), CONSOLE_CLIENTS)),
                cx,
            ))
            .child(self.instruction(
                2,
                l(
                    "Açılan pencerede \"JSON'u indir\"e bas. İnen dosyanın adı client_secret_….json gibidir.",
                    "In the window that opens, press \"Download JSON\". The file is named like client_secret_….json.",
                ),
                None,
                cx,
            ))
            .child(self.instruction(
                3,
                l("İndirdiğin dosyayı buradan seç. Uplech bir kopyasını saklar.", "Choose the downloaded file here. Uplech keeps a copy."),
                None,
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(pick_status(secret, l("Henüz dosya seçilmedi", "No file chosen yet"), cx))
                    .child(
                        Button::new("onb-pick-secret")
                            .label(l("Dosyayı seç…", "Choose file…"))
                            .icon(IconName::File)
                            .when(!picked, |b| b.primary())
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.pick_secret(window, cx))),
                    ),
            )
            .child(self.tip(
                if picked { "circle-check" } else { "key-round" },
                if picked {
                    l(
                        "Harika! İlk yüklemede tarayıcıda Google girişi açılır; \"Google bu uygulamayı doğrulamadı\" uyarısında Devam'a basman yeterli.",
                        "Great! Google sign-in opens in the browser on the first upload; at \"Google hasn't verified this app\" just press Continue.",
                    )
                } else {
                    l(
                        "Bu dosya bir şifre değildir ama kimseyle paylaşma. Takılırsan bu adımı atlayıp sonra Ayarlar > Google hesabı'ndan seçebilirsin.",
                        "This file isn't a password, but don't share it. If you get stuck, skip this step and choose it later in Settings > Google account.",
                    )
                },
                cx,
            ))
            .into_any_element()
    }

    fn quick_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_5()
            .child(setting(
                "languages",
                l("Dil", "Language"),
                RadioGroup::horizontal("onb-language")
                    .children(Language::ALL.map(|lang| lang.label()))
                    .selected_index(Language::ALL.iter().position(|lang| *lang == self.language))
                    .on_change(cx.listener(|this, ix: &usize, window, cx| this.set_language(Language::ALL[*ix], window, cx)))
                    .into_any_element(),
                cx,
            ))
            .child(setting(
                "sun-moon",
                l("Tema", "Theme"),
                RadioGroup::horizontal("onb-theme")
                    .children(queue::ThemeChoice::ALL.map(|t| t.label()))
                    .selected_index(queue::ThemeChoice::ALL.iter().position(|t| *t == self.theme))
                    .on_change(cx.listener(|this, ix: &usize, window, cx| {
                        this.set_theme(queue::ThemeChoice::ALL[*ix], window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ))
            .child(setting(
                "eye",
                l("Varsayılan görünürlük", "Default visibility"),
                self.privacy_radio("onb-privacy", self.default_privacy, cx, Self::set_default_privacy).into_any_element(),
                cx,
            ))
            .child(setting(
                "app-window",
                l("Uygulama", "App"),
                v_flex()
                    .gap_3()
                    .child(
                        Switch::new("onb-notifications")
                            .label(l("Video hazır olunca Windows bildirimi göster", "Notify me when a video is ready"))
                            .checked(self.notifications)
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.notifications = *on;
                                this.persist();
                                cx.notify();
                            })),
                    )
                    .child(
                        Switch::new("onb-close-to-tray")
                            .label(l("Kapatınca tepsiye küçült, yüklemeler sürsün", "Hide in the tray on close and keep uploading"))
                            .checked(self.close_to_tray)
                            .on_change(cx.listener(|this, on: &bool, _, cx| {
                                this.close_to_tray = *on;
                                this.persist();
                                cx.notify();
                            })),
                    )
                    .child(
                        Switch::new("onb-autostart")
                            .label(l("Oturum açınca çalıştır", "Run at sign-in"))
                            .checked(self.autostart)
                            .on_change(cx.listener(|this, on: &bool, _, cx| this.set_autostart(*on, cx))),
                    )
                    .child(
                        Switch::new("onb-reduce-motion")
                            .label(l("Animasyonları azalt", "Reduce animations"))
                            .checked(self.reduce_motion)
                            .on_change(cx.listener(|this, on: &bool, _, cx| this.set_reduce_motion(*on, cx))),
                    )
                    .into_any_element(),
                cx,
            ))
            .into_any_element()
    }

    fn ready(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let badge = div()
            .size(px(96.))
            .rounded_full()
            .bg(theme.primary.opacity(0.14))
            .flex()
            .items_center()
            .justify_center()
            .child(img(ImageSource::Image(self.logo.clone())).size(px(60.)));
        v_flex()
            .gap_5()
            .items_center()
            .py_4()
            .child(motion::enter(badge, "ready-badge", 700, 0.0, 0., 18., cx))
            .child(self.tip(
                "circle-user",
                l(
                    "Bir video ekle, yeter. İlk yüklemede tarayıcında Google girişi açılır; YouTube kanalının olduğu hesabı seç.",
                    "Just add a video. On the first upload, Google sign-in opens in your browser; choose the account that has your YouTube channel.",
                ),
                cx,
            ).w_full())
            .child(motion::enter(
                div()
                    .max_w(px(480.))
                    .text_center()
                    .text_color(theme.muted_foreground)
                    .child(l(
                        "Uplech hoşuna giderse GitHub'da bir yıldız bırakmayı ve Microsoft Store'da değerlendirme yazmayı unutma. Bu, projenin büyümesine çok yardım ediyor 💖",
                        "If you like Uplech, don't forget to leave a star on GitHub and a review on the Microsoft Store. It helps the project grow a lot 💖",
                    )),
                "ready-text",
                700,
                0.2,
                0.,
                12.,
                cx,
            ))
            .child(motion::enter(
                h_flex().gap_2().child(
                    Button::new("onb-star")
                        .label(l("GitHub'da yıldız ver", "Star on GitHub"))
                        .icon(app_icon("github"))
                        .outline()
                        .on_click(|_, _, cx| cx.open_url(update::REPO_URL)),
                ),
                "ready-actions",
                700,
                0.35,
                0.,
                12.,
                cx,
            ))
            .into_any_element()
    }
}

/// A labelled block on the settings screen.
fn setting(icon: &'static str, label: &'static str, control: AnyElement, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(app_icon(icon).small().text_color(theme.muted_foreground))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(label)),
        )
        .child(control)
}
