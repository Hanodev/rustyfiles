//! What the small window shows for a setting that is about doing something: a pointer that does it. By the setting's source title.

use super::scene::{Act, BIN, DOCUMENTS, DOWNLOADS, From, HOME, MUSIC, PICTURES, PROJECTS, SETTINGS, Scene, Spot, Step};
use crate::settings::{ClickPref, Settings};
use crate::settings_nav::Sub;

/// The small window a section of the page starts with.
pub(super) fn start(sub: Sub) -> Scene {
    match sub {
        Sub::AppearanceHome => Scene::new(&[HOME, PICTURES]),
        Sub::TwinPane => Scene::new(&[DOCUMENTS, MUSIC]).with_other(PICTURES),
        Sub::FilesView | Sub::FilesThumbnails | Sub::FilesLayout | Sub::FilesBehaviour | Sub::FilesSizes | Sub::Tags => Scene::new(&[DOCUMENTS, PICTURES]),
        _ => Scene::new(&[DOCUMENTS, PICTURES, MUSIC]),
    }
}

/// The steps for the setting `title` (its source text), with the settings the preview is drawn with. None: the picture says it.
pub(super) fn steps(title: &str, s: &Settings) -> Vec<Step> {
    use Step::{Do, Move, Press, Wait};
    let say = |t: &'static str| Do(Act::Say(t));
    let twice = |spot: Spot| vec![Move(spot), Press, Press];
    let then = |mut first: Vec<Step>, rest: Vec<Step>| {
        first.extend(rest);
        first
    };
    let nothing = "Bir şey olmaz";
    match title {
        "Başka programlardan açılan klasörler şurada açılsın" => vec![say("Başka bir program bir klasör açar"), Wait(1000), Do(Act::Quiet), Do(Act::Open(DOWNLOADS, From::Outside))],
        "rustyfiles'ı yeniden başlatmak açık pencereyi öne getirsin" => vec![say("rustyfiles yeniden başlatılır"), Wait(1000), Do(Act::Quiet), Do(Act::Launch)],
        "Klasör zaten bir sekmede açıksa yenisini açmak yerine o sekmeye geç" => vec![Move(Spot::Side(PICTURES)), Press, Do(Act::Open(PICTURES, From::NewTab))],
        "Listeden açılan klasörler yeni sekmede açılsın" => then(twice(Spot::File("projects")), vec![Do(Act::Open(PROJECTS, From::List))]),
        "Yer imlerini yeni sekmede aç" => vec![Move(Spot::Bookmark(DOWNLOADS)), Press, Do(Act::Open(DOWNLOADS, From::Bookmarks))],
        "Kenar çubuğundakileri yeni sekmede aç" => vec![Move(Spot::Side(PICTURES)), Press, Do(Act::Open(PICTURES, From::Sidebar))],
        "Ayarlar ve Geri Dönüşüm Kutusu yeni sekmede açılsın" => vec![Move(Spot::Side(BIN)), Press, Do(Act::Open(BIN, From::Pages)), Wait(700), Do(Act::Open(SETTINGS, From::Pages))],
        "Kayıtlı oturumlar bu pencerede açılsın" => vec![say("Kayıtlı bir oturum açılır"), Wait(1000), Do(Act::Quiet), Do(Act::Session)],
        "rustyfiles açılınca" => vec![Do(Act::Shut), Wait(700), Do(Act::Start)],
        "Yeni sekme şunu açar" | "Yeni sekmeler geçerli sekmenin yanında açılsın" | "Yeni sekmeleri çift bölmeyle aç" => vec![Move(Spot::Plus), Press, Do(Act::Plus)],
        "Yeni sekme zaten açıksa ona geç" => vec![Move(Spot::Plus), Press, Do(Act::Plus), Wait(500), Move(Spot::Tab(0)), Press, Do(Act::Switch(0)), Wait(300), Move(Spot::Plus), Press, Do(Act::Plus)],
        "Yeni sekmede açılan klasöre her zaman geç" => vec![Move(Spot::File("projects")), Press, Do(Act::Open(PROJECTS, From::NewTab))],
        "Yeni sekmede adres çubuğuna yaz" => {
            let mut v = vec![Move(Spot::Plus), Press, Do(Act::Plus)];
            if s.new_tab_address {
                v.extend(typing(Act::Type, &["C", "C:", "C:\\", "C:\\M", "C:\\Mu"]));
            }
            v
        }
        "Son sekme kapatılınca" => vec![Do(Act::OneTab), Wait(300), Move(if s.tab_close_buttons { Spot::Close(0) } else { Spot::Tab(0) }), Press, Do(Act::Close(0))],
        "Sekmeye çift tıklayınca kapat" => then(twice(Spot::Tab(1)), vec![Do(if s.double_click_closes_tab { Act::Close(1) } else { Act::Switch(1) })]),
        "Kullanılmayan sekmeleri kapat" => match s.close_unused_tabs_hours {
            0 => vec![say("Sekmeler açık kalır")],
            _ => vec![Wait(500), say("Bir süre sonra"), Wait(900), Do(Act::Close(2)), Do(Act::Quiet)],
        },
        "Geniş pencerelerde fare tekerleğiyle sekme değiştir" => match s.tab_wheel_switch {
            true => vec![Move(Spot::Tab(0)), Wait(200), Do(Act::Switch(1)), Wait(450), Do(Act::Switch(2))],
            false => vec![Move(Spot::Tab(0))],
        },
        "Ctrl+1–9 ile sekmeler arasında geç" => then(vec![say("Ctrl+2"), Wait(700)], if s.ctrl_number_tabs { vec![Do(Act::Switch(1))] } else { vec![say(nothing)] }),
        "Ctrl+9 son sekmeye geçsin" => then(vec![say("Ctrl+9"), Wait(700)], if s.ctrl_9_last_tab { vec![Do(Act::Switch(2))] } else { vec![say("Dokuzuncu sekme yok")] }),
        "\"Klasörde göster\" istekleri tek bölmede açılsın" => vec![say("Tarayıcı indirilen dosyayı gösterir"), Wait(1000), Do(Act::Quiet), Do(Act::Reveal)],
        "Çift bölme kapanınca kapanan bölme" => vec![Wait(700), Do(Act::CloseDual)],
        "Sekmenin üzerine gelince öbür bölmenin klasörü" if s.dual_pane_tab_card => vec![Move(Spot::Tab(0)), Wait(200), Do(Act::TabCard)],
        "Adres çubuğundan komut çalıştır" => then(
            then(vec![Move(Spot::Address), Press], typing(Act::Type, &["c", "cm", "cmd"])),
            vec![Wait(300), say(if s.address_commands { "Komut istemi bu klasörde açılır" } else { "“cmd” bulunamaz" })],
        ),
        "Yol çubuğunda sürücüye tıklayınca sürücü listesini aç" => then(vec![Move(Spot::Drive), Press], if s.drive_menu_on_path_click { vec![Do(Act::Drives)] } else { Vec::new() }),
        "Sürüklenen yer imine yer açılsın" if s.bookmarks_live_drag => vec![Move(Spot::Bookmark(PROJECTS)), Press, Do(Act::DropRoom), Move(Spot::Bookmark(DOWNLOADS))],
        "Açık klasörü izle" => vec![Move(Spot::Side(PICTURES)), Press, Do(Act::Open(PICTURES, From::Sidebar))],
        "Bu bilgisayar yerine Ana Sayfayı aç" => vec![say("Bu bilgisayar açılır"), Wait(1000), say(if s.this_pc_opens_home { "Ana Sayfa gelir" } else { "Bu bilgisayar gelir" })],

        "Öğeleri tek tıklamayla aç" => then(
            vec![Move(Spot::File("projects")), Press],
            match s.single_click {
                ClickPref::Folders | ClickPref::Always => vec![Do(Act::Open(PROJECTS, From::List))],
                ClickPref::Home => vec![Do(Act::Select("projects")), say("Yalnızca Ana Sayfa'da")],
                ClickPref::Never => vec![Do(Act::Select("projects"))],
            },
        ),
        "Boş alana çift tıklayınca üst klasöre çık" => then(twice(Spot::Empty), vec![if s.double_click_up { Do(Act::Up) } else { say(nothing) }]),
        "Orta tuşa tıklayınca üst klasöre çık" => vec![Move(Spot::Empty), Press, if s.middle_click_up { Do(Act::Up) } else { say(nothing) }],
        "Ctrl+çift tıklamayla klasörü yeni sekmede aç" => then(vec![say("Ctrl + çift tıklama")], then(twice(Spot::File("projects")), vec![if s.ctrl_double_new_tab { Do(Act::Open(PROJECTS, From::NewTab)) } else { say("Explorer'daki gibi") }])),
        "Çift bölmede Ctrl+çift tıklamayla klasörü diğer bölmede aç" => then(
            vec![Do(Act::Dual(PICTURES)), say("Ctrl + çift tıklama")],
            then(twice(Spot::File("projects")), vec![if s.ctrl_double_other_pane { Do(Act::Dual(PROJECTS)) } else { say("Explorer'daki gibi") }]),
        ),
        "Üzerine gelince ayrıntıları göster" if s.item_hover_details => vec![Move(Spot::File("notes")), Wait(200), Do(Act::HoverCard("notes"))],
        "Üzerine gelince klasör boyutlarını hesapla" | "Üzerine gelince klasör içeriğini göster" if s.item_hover_details => vec![Move(Spot::File("projects")), Wait(200), Do(Act::HoverCard("projects"))],
        "Klasörde yazınca" => {
            if s.type_to_search {
                typing(Act::Search, &["s", "so", "son", "song"])
            } else if s.type_to_filter {
                let mut v = typing(Act::Filter, &["s", "so"]);
                if s.filter_arrow_navigation {
                    v.extend([Wait(400), Do(Act::Select("song"))]);
                }
                v
            } else {
                vec![say("S"), Wait(500), Do(Act::Select("song"))]
            }
        }
        "Üzerine gelince seç" => {
            let mut v = Vec::new();
            for name in ["budget", "song"] {
                v.push(Move(Spot::File(name)));
                if s.select_on_hover {
                    v.push(Do(Act::Select(name)));
                }
                v.push(Wait(300));
            }
            v
        }
        "Satırın boş yerinden sürükleyince seçim kutusu çizilsin" => vec![Move(Spot::File("budget")), Press, if s.row_selection_box { Do(Act::Box) } else { say("Öğe sürüklenir") }],
        "Ayrıntılar'da seçim kutusu yalnızca sütunların içinden başlasın" => vec![Move(Spot::Empty), Press, if s.details_box_in_columns { say(nothing) } else { Do(Act::Box) }],
        "Yukarı çıkınca önceki klasörü seç" => vec![Do(Act::Open(PROJECTS, From::List)), Wait(800), Do(Act::Up)],
        "Videoların ve 3B modellerin üzerinde kaydır" if s.tile_flip => {
            let mut v = vec![Move(Spot::File("trip"))];
            for i in 0..=12 {
                v.extend([Do(Act::Scrub(i as f32 / 12.)), Wait(110)]);
            }
            v
        }
        "Seslerin dalga biçimi" if s.sound_waves && s.sound_hover_play => vec![Move(Spot::File("song")), Do(Act::PlaySound)],
        "Yüklenirken Windows simgeleri" => vec![Do(Act::Loading(true)), say("Resimler yüklenirken"), Wait(1500), Do(Act::Loading(false)), Do(Act::Quiet)],
        _ => Vec::new(),
    }
}

fn typing(act: fn(&'static str) -> Act, parts: &[&'static str]) -> Vec<Step> {
    parts.iter().flat_map(|t| [Step::Do(act(t)), Step::Wait(140)]).collect()
}

/// Every setting that has a demo (for the look-up from the shown title, and the tests).
pub(super) const TITLES: &[&str] = &[
    "Başka programlardan açılan klasörler şurada açılsın",
    "rustyfiles'ı yeniden başlatmak açık pencereyi öne getirsin",
    "Klasör zaten bir sekmede açıksa yenisini açmak yerine o sekmeye geç",
    "Listeden açılan klasörler yeni sekmede açılsın",
    "Yer imlerini yeni sekmede aç",
    "Kenar çubuğundakileri yeni sekmede aç",
    "Ayarlar ve Geri Dönüşüm Kutusu yeni sekmede açılsın",
    "Kayıtlı oturumlar bu pencerede açılsın",
    "rustyfiles açılınca",
    "Yeni sekme şunu açar",
    "Yeni sekmeler geçerli sekmenin yanında açılsın",
    "Yeni sekmeleri çift bölmeyle aç",
    "Yeni sekme zaten açıksa ona geç",
    "Yeni sekmede açılan klasöre her zaman geç",
    "Yeni sekmede adres çubuğuna yaz",
    "Son sekme kapatılınca",
    "Sekmeye çift tıklayınca kapat",
    "Kullanılmayan sekmeleri kapat",
    "Geniş pencerelerde fare tekerleğiyle sekme değiştir",
    "Ctrl+1–9 ile sekmeler arasında geç",
    "Ctrl+9 son sekmeye geçsin",
    "\"Klasörde göster\" istekleri tek bölmede açılsın",
    "Çift bölme kapanınca kapanan bölme",
    "Sekmenin üzerine gelince öbür bölmenin klasörü",
    "Adres çubuğundan komut çalıştır",
    "Yol çubuğunda sürücüye tıklayınca sürücü listesini aç",
    "Sürüklenen yer imine yer açılsın",
    "Açık klasörü izle",
    "Bu bilgisayar yerine Ana Sayfayı aç",
    "Öğeleri tek tıklamayla aç",
    "Boş alana çift tıklayınca üst klasöre çık",
    "Orta tuşa tıklayınca üst klasöre çık",
    "Ctrl+çift tıklamayla klasörü yeni sekmede aç",
    "Çift bölmede Ctrl+çift tıklamayla klasörü diğer bölmede aç",
    "Üzerine gelince ayrıntıları göster",
    "Üzerine gelince klasör boyutlarını hesapla",
    "Üzerine gelince klasör içeriğini göster",
    "Klasörde yazınca",
    "Üzerine gelince seç",
    "Satırın boş yerinden sürükleyince seçim kutusu çizilsin",
    "Ayrıntılar'da seçim kutusu yalnızca sütunların içinden başlasın",
    "Yukarı çıkınca önceki klasörü seç",
    "Videoların ve 3B modellerin üzerinde kaydır",
    "Seslerin dalga biçimi",
    "Yüklenirken Windows simgeleri",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A renamed setting would lose its demo unnoticed; and a demo's words need their English.
    #[test]
    fn every_demo_is_of_a_setting_on_a_page() {
        let page = include_str!("../settings_view.rs");
        for title in TITLES {
            let written = title.replace('"', "\\\"");
            assert!(page.contains(&format!("t!(\"{written}\")")), "no page draws {title:?}");
        }
        let all_on = Settings {
            item_hover_details: true,
            tile_flip: true,
            dual_pane_tab_card: true,
            bookmarks_live_drag: true,
            sound_waves: true,
            sound_hover_play: true,
            close_unused_tabs_hours: 1,
            ..Default::default()
        };
        for s in [Settings::default(), all_on.clone()] {
            for title in TITLES {
                for step in steps(title, &s) {
                    if let Step::Do(Act::Say(text)) = step {
                        assert!(text.starts_with("Ctrl+") || text == "S" || crate::i18n_en::EN.iter().any(|(k, _)| *k == text), "{text:?} has no English");
                    }
                }
            }
        }
        for title in TITLES {
            assert!(!steps(title, &all_on).is_empty(), "{title:?} shows nothing");
        }
    }

    /// Each demo runs to its end on its section's window.
    #[test]
    fn every_demo_plays() {
        for on in [false, true] {
            let s = Settings { open_folders_in_new_tab: on, sidebar_in_new_tab: on, reuse_existing_tab: on, sessions_in_this_window: on, double_click_up: on, ..Default::default() };
            for sub in [Sub::Tabs, Sub::TwinPane, Sub::FilesBehaviour] {
                for title in TITLES {
                    let mut scene = start(sub);
                    for step in steps(title, &s) {
                        if let Step::Do(act) = step {
                            scene.act(act, &s);
                        }
                        assert!(scene.active < scene.tabs.len());
                    }
                }
            }
        }
    }
}
