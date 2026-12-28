//! The sections of the two longest pages of Settings, Tabs and layout and File list: what stands in which, in which order, under
//! which small heading, and which switches are chips of one row.
//!
//! WHY a table and not the order of the code: the rows of one section are made by several page functions, and what people read is
//! decided here in one place. A row the table does not name is never lost: it stands at the end of its page's section.
//!
//! The order inside a section: what turns its parts on, then choices with pictures, then the other choices, then the switches that
//! are chips of one row, and last the switches that stand alone or have settings of their own under them. WHY: with a switch, a
//! picture and a list in turn, every row had to be read anew to see what it was.
//!
//! The titles are the settings' own (their Turkish source texts), which the search, the links and the reset arrows find them by. In
//! a section most of a title is said already ("Close buttons on tabs", under Tabs), so the row shows a shorter one ([`short`]).

use gpui::{AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, ParentElement as _, Pixels, SharedString, Styled as _, Window, div, px};
use rf_ui::tokens::space;
use rf_ui::{IconName as L, h_flex, v_flex};

use crate::settings_nav::{Cat, Sub, cat_of};
use crate::settings_panes::INSET;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Item {
    /// A setting with everything under it, by its title.
    Row(&'static str),
    /// Switches that are ticked in one row, under one name.
    Chips(&'static str, &'static [&'static str]),
    /// A small heading over the settings after it.
    Head(&'static str),
}

pub(crate) struct Group {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: L,
    /// The page its settings belong to: where a link to that page leads.
    pub sub: Sub,
    pub items: &'static [Item],
    /// The pages whose rows the table does not name come after the others here.
    pub rest: &'static [Sub],
}

use Item::{Chips, Head, Row};

const TABS: &[Group] = &[
    Group {
        key: "tabs-opening",
        name: "Açma",
        icon: L::FolderOpen,
        sub: Sub::TabsOpening,
        items: &[
            Head("Başlangıçta"),
            Row("rustyfiles açılınca"),
            Row("Raf, öğelerini saklasın"),
            Chips(
                "Yeni sekmede aç",
                &["Listeden açılan klasörler yeni sekmede açılsın", "Kenar çubuğundakileri yeni sekmede aç", "Yer imlerini yeni sekmede aç", "Ayarlar ve Geri Dönüşüm Kutusu yeni sekmede açılsın"],
            ),
            Row("Klasör zaten bir sekmede açıksa yenisini açmak yerine o sekmeye geç"),
            Head("Dışarıdan"),
            Row("Başka programlardan açılan klasörler şurada açılsın"),
            Row("rustyfiles'ı yeniden başlatmak açık pencereyi öne getirsin"),
            Row("Kayıtlı oturumlar bu pencerede açılsın"),
        ],
        rest: &[Sub::TabsOpening],
    },
    Group {
        key: "tabs-new",
        name: "Yeni sekmeler",
        icon: L::Plus,
        sub: Sub::Tabs,
        items: &[
            Row("Yeni sekme şunu açar"),
            Chips(
                "Yeni sekme açınca",
                &["Yeni sekmeler geçerli sekmenin yanında açılsın", "Yeni sekmede açılan klasöre her zaman geç", "Yeni sekme zaten açıksa ona geç", "Yeni sekmede adres çubuğuna yaz"],
            ),
        ],
        rest: &[],
    },
    Group {
        key: "tabs-look",
        name: "Sekme görünüşü",
        icon: L::PanelTop,
        sub: Sub::Tabs,
        items: &[
            Row("Dikey sekmeler"),
            Row("Etkin olmayan sekmeler"),
            Chips("Sekmede göster", &["Sekmelerde kapatma düğmesi", "Sekmelerde terminal düğmesi", "Sekmede klasörün yolu"]),
            Chips("Sekmelerin yerleşimi", &["Sekmeler adları kadar geniş", "Sekmenin simgesi ve adı ortada", "Pencere büyükken sekmeler ekranın üst kenarına kadar"]),
        ],
        rest: &[Sub::Tabs],
    },
    Group {
        key: "tabs-closing",
        name: "Kapatma ve geçiş",
        icon: L::X,
        sub: Sub::Tabs,
        items: &[
            Row("Son sekme kapatılınca"),
            Row("Kullanılmayan sekmeleri kapat"),
            Chips("Fareyle", &["Sekmeye çift tıklayınca kapat", "Geniş pencerelerde fare tekerleğiyle sekme değiştir"]),
            Row("Ctrl+1–9 ile sekmeler arasında geç"),
        ],
        rest: &[],
    },
    Group {
        key: "tabs-panes",
        name: "Çift bölme",
        icon: L::Columns2,
        sub: Sub::TwinPane,
        items: &[
            Row("Bölmeler"),
            Row("Çift bölme kapanınca kapanan bölme"),
            Chips("Her bölmede", &["Çift bölmede her bölmenin yolu", "Çift bölmede her bölmenin Geri ve Yukarı düğmeleri"]),
            Chips("Sekmede", &["Sekme başlığında iki klasör", "Sekmenin üzerine gelince öbür bölmenin klasörü"]),
            Row("İkinci bölme yan bölme olarak kalsın"),
            Row("İkinci bölme seçilen klasörleri göstersin"),
            Row("Yeni sekmeleri çift bölmeyle aç"),
        ],
        rest: &[Sub::TwinPane],
    },
    Group {
        key: "tabs-toolbar",
        name: "Araç çubuğu",
        icon: L::Wrench,
        sub: Sub::AppearanceBars,
        items: &[
            Row("Araç çubuğunu göster (Ctrl+Shift+B)"),
            Row("Araç çubuğu düğmeleri"),
            Row("Simge boyutu"),
            Row("Araç çubuğunun yüksekliği"),
            Chips("Ayrıca göster", &["Diğer menüsünde Çıkış", "Tüm grupları daralt / genişlet"]),
            Row("Araç çubuğu Ana Sayfa'da da kalsın"),
        ],
        rest: &[Sub::AppearanceBars],
    },
    Group {
        key: "tabs-address",
        name: "Adres çubuğu",
        icon: L::TextCursorInput,
        sub: Sub::AppearanceBars,
        items: &[
            Chips(
                "Adres çubuğunda",
                &["Adres çubuğundan komut çalıştır", "Yol çubuğunda sürücüye tıklayınca sürücü listesini aç", "Adres çubuğunda klasörlerin gerçek adları", "Adres çubuğunda ok yerine eğik çizgi", "Ayarlar"],
            ),
            Chips("Yer imleri", &["Yer imleri çubuğu", "Sürüklenen yer imine yer açılsın"]),
        ],
        rest: &[],
    },
    Group {
        key: "tabs-sidebar",
        name: "Kenar çubuğu",
        icon: L::PanelLeft,
        sub: Sub::AppearanceSidebar,
        items: &[
            Chips(
                "Kenar çubuğu bölümleri",
                &["Sürücüler", "Cihazlar", "Bulut ve Linux", "Ağ", "Etiketler", "Geri Dönüşüm Kutusu", "Kullanıcı klasörleri", "Klasör grupları", "Projeler", "Kütüphaneler", "Klasör ağacı"],
            ),
            Chips("Projelerin hatırladıkları", &["Projeler sekmelerini hatırlasın", "Projeler klasör görünümlerini hatırlasın"]),
            Row("Son klasörler"),
            Row("Geri Dönüşüm Kutusu'nun yeri"),
            Row("Açık klasörü izle"),
            Head("Boyut"),
            Row("Kenar çubuğu satırları"),
            Row("Kenar çubuğunda simge boyutu"),
            Row("Kenar çubuğunda yazı boyutu"),
            Row("Dar kenar çubuğu (yalnızca simgeler)"),
            Chips("Sürücülerde göster", &["Sürücülerin doluluk çubuğu", "Sürücü alanı sayıyla", "Boş alanı göster", "Güvenle çıkar düğmesi"]),
            Row("Ağ sürücüleri Ağ bölümünde"),
        ],
        rest: &[Sub::AppearanceSidebar],
    },
    Group {
        key: "tabs-home",
        name: "Ana Sayfa",
        icon: L::House,
        sub: Sub::AppearanceHome,
        items: &[
            Chips("Ana sayfa bölümleri", &["Hızlı Erişim", "Sürücüler", "Cihazlar", "Ağ konumları", "Etiketler", "Son kullanılanlar"]),
            Chips("Sürücülerin gösterimi", &["Sürücüleri liste olarak göster", "Sürücüleri gruplara ayır"]),
            Chips("Gösterilen gruplar", &["Yerel diskler", "Çıkarılabilir sürücüler", "Ağ sürücüleri"]),
            Chips("Bu bilgisayar", &["Ana sayfanın adı \"Bu bilgisayar\" olsun", "Bu bilgisayar yerine Ana Sayfayı aç"]),
            Row("Son kullanılanlarda indirilen ve kopyalanan dosyalar"),
        ],
        rest: &[Sub::AppearanceHome],
    },
];

const FILES: &[Group] = &[
    Group {
        key: "files-names",
        name: "Adlar",
        icon: L::Eye,
        sub: Sub::FilesView,
        items: &[
            Chips(
                "Göster",
                &["Gizli öğeleri göster", "Korunan işletim sistemi dosyaları da", "Nokta ile başlayan dosyaları göster", "Dosya uzantılarını göster", "Kısayol uzantılarını gizle"],
            ),
            Row("Dosyaları ada göre gizle"),
        ],
        rest: &[],
    },
    Group {
        key: "files-look",
        name: "Görünüş",
        icon: L::Rows3,
        sub: Sub::FilesView,
        items: &[
            Row("Kılavuz çizgileri"),
            Row("Seçili dosyalar"),
            Chips("Satırlar", &["Sıkışık öğeler", "Dönüşümlü satır renkleri", "Son değişiklikler ısı haritası"]),
            Row("Isı haritası stili"),
            Row("Isı haritası tarihi"),
            Chips("Ayrıca göster", &["Seçerken onay kutularını göster", "Listenin başında üst klasör (..) satırı", "Diğer programların simge rozetleri", "Kısayol oklarını gizle"]),
            Row("Son öğenin ötesine kaydır"),
        ],
        rest: &[Sub::FilesView],
    },
    Group { key: "files-thumbnails", name: "Küçük resimler", icon: L::Image, sub: Sub::FilesThumbnails, items: &[
            Row("Küçük resimleri göster"),
            Row("Videolarda oynat işareti"),
            Row("Seslerin dalga biçimi"),
            Row("Yüklenirken Windows simgeleri"),
            Row("…önizleme panelinde"),
            Chips("Küçük resim göster", &["Liste düzeninde de", "Klasörlerin küçük resimlerini gizle"]),
            Chips(
                "Her küçük resimde",
                &["Küçük resimlerde uygulamanın simgesi", "Videoların ve 3B modellerin üzerinde kaydır", "Çok küçük resimlerin pikselleri keskin", "Küçük resim dosyaları gerçek boyutunda"],
            ),
        ], rest: &[Sub::FilesThumbnails] },
    Group {
        key: "files-details",
        name: "Ayrıntılar",
        icon: L::List,
        sub: Sub::FilesLayout,
        items: &[
            Chips(
                "Sütunlar",
                &[
                    "Değiştirme tarihi",
                    "Oluşturma tarihi",
                    "Tür",
                    "Boyut",
                    "Süre",
                    "Dosya etiketi",
                    "Git durumu",
                    "Eşitleme durumu",
                    "Son commit mesajı",
                    "Commit yazarı",
                    "Commit tarihi",
                    "Commit kimliği",
                ],
            ),
            Row("Satır boyutu (Ayrıntılar)"),
            Row("Boyut sütununun birimi"),
            Row("Boş kalan genişliği Ad sütunu alsın"),
        ],
        rest: &[],
    },
    Group {
        key: "files-grid",
        name: "Izgara",
        icon: L::LayoutGrid,
        sub: Sub::FilesView,
        items: &[
            Row("Simge boyutu (Izgara)"),
            Row("Izgarada ad satırları"),
            Chips("Döşemeler", &["Izgarada adın altında boyut", "Döşemeler satırı doldurur", "Döşemeleri ortala"]),
        ],
        rest: &[],
    },
    Group {
        key: "files-columns",
        name: "Sütun görünümü",
        icon: L::Columns3,
        sub: Sub::FilesLayout,
        items: &[
            Chips(
                "Davranış",
                &["Sütun görünümünü açılan klasörden başlat", "Boş yere tıklayınca sonraki sütunlar açık kalsın", "Sütun görünümünde klasör hiçbir şey seçilmeden açılsın"],
            ),
        ],
        rest: &[],
    },
    Group {
        key: "files-sorting",
        name: "Düzen ve sıralama",
        icon: L::ArrowUpDown,
        sub: Sub::FilesLayout,
        items: &[
            Head("Klasörler"),
            Row("Yeni klasörlerin düzeni"),
            Row("Her klasörde aynı düzen ve sıralama"),
            Head("Sıra"),
            Row("Sırala"),
            Chips("Sıralarken", &["Azalan sırada", "Önce klasörler", "Önce klasörler yalnızca ada göre sıralamada", "Klasörler sıralamayla birlikte döner"]),
            Head("Gruplar"),
            Row("Gruplandır"),
            Row("Daraltılan grupları hatırla"),
        ],
        rest: &[Sub::FilesLayout],
    },
    Group {
        key: "files-mouse",
        name: "Fare ve yazma",
        icon: L::Mouse,
        sub: Sub::FilesBehaviour,
        items: &[
            Row("Öğeleri tek tıklamayla aç"),
            Row("Klasörde yazınca"),
            Chips("Ctrl+çift tıklama", &["Ctrl+çift tıklamayla klasörü yeni sekmede aç", "Çift bölmede Ctrl+çift tıklamayla klasörü diğer bölmede aç"]),
            Chips("Boş alandan üst klasöre çık", &["Boş alana çift tıklayınca üst klasöre çık", "Orta tuşa tıklayınca üst klasöre çık"]),
            Row("Yukarı çıkınca önceki klasörü seç"),
            Row("Üzerine gelince ayrıntıları göster"),
        ],
        rest: &[Sub::FilesBehaviour],
    },
    Group {
        key: "files-selecting",
        name: "Seçme",
        icon: L::ListChecks,
        sub: Sub::FilesBehaviour,
        items: &[
            Chips("Seçim kutusu", &["Satırın boş yerinden sürükleyince seçim kutusu çizilsin", "Ayrıntılar'da seçim kutusu yalnızca sütunların içinden başlasın"]),
            Row("Üzerine gelince seç"),
            Row("Ayrıntılar'da yalnızca ad ve simge seçsin"),
        ],
        rest: &[],
    },
    Group {
        key: "files-sizes",
        name: "Klasör boyutları",
        icon: L::HardDrive,
        sub: Sub::FilesSizes,
        items: &[
            Row("Klasör boyutlarını hesapla"),
            Chips("Klasörün üzerine gelince göster", &["Üzerine gelince klasör boyutlarını hesapla", "Üzerine gelince klasör içeriğini göster"]),
            Row("Klasör boyutlarını Everything'den al"),
            Row("Tüm klasör boyutları için düğme"),
            Row("Klasör boyutu yalnızca istenince"),
            Row("En küçük kopya dosya"),
        ],
        rest: &[Sub::FilesSizes],
    },
    Group { key: "files-tags", name: "Etiketler", icon: L::Tag, sub: Sub::Tags, items: &[], rest: &[Sub::Tags] },
];

/// The sections of a category's page, when it has a table here.
pub(crate) fn of(cat: Cat) -> Option<&'static [Group]> {
    match cat {
        Cat::Tabs => Some(TABS),
        Cat::Files => Some(FILES),
        _ => None,
    }
}

/// Whether the rows of `sub` are put in the order of a table.
pub(crate) fn arranged(sub: Sub) -> bool {
    of(cat_of(sub)).is_some()
}

/// The shown name of the chip or the row: shorter than the setting's title where its section and its group say the rest.
const SHORT: &[(&str, &str)] = &[
    ("Klasör zaten bir sekmede açıksa yenisini açmak yerine o sekmeye geç", "Zaten açıksa o sekmeye geç"),
    ("Listeden açılan klasörler yeni sekmede açılsın", "Klasörler"),
    ("Kenar çubuğundakileri yeni sekmede aç", "Kenar çubuğu"),
    ("Yer imlerini yeni sekmede aç", "Yer imleri"),
    ("Ayarlar ve Geri Dönüşüm Kutusu yeni sekmede açılsın", "Ayarlar, Geri Dönüşüm Kutusu"),
    ("Başka programlardan açılan klasörler şurada açılsın", "Başka programlardan gelen klasörler"),
    ("rustyfiles'ı yeniden başlatmak açık pencereyi öne getirsin", "Yeniden başlatınca açık pencereyi göster"),
    ("Yeni sekme zaten açıksa ona geç", "Açık yeni sekmeyi kullan"),
    ("Yeni sekmede açılan klasöre her zaman geç", "Hemen o sekmeye geç"),
    ("Yeni sekmeler geçerli sekmenin yanında açılsın", "Geçerli sekmenin yanında aç"),
    ("Yeni sekmede adres çubuğuna yaz", "Adres çubuğunda başla"),
    ("Sekmelerde kapatma düğmesi", "Kapatma düğmesi"),
    ("Sekmelerde terminal düğmesi", "Terminal düğmesi"),
    ("Sekmede klasörün yolu", "Tam yol"),
    ("Sekmeler adları kadar geniş", "Adları kadar geniş"),
    ("Sekmenin simgesi ve adı ortada", "Adları ortala"),
    ("Pencere büyükken sekmeler ekranın üst kenarına kadar", "Büyük pencerede üst kenara kadar"),
    ("Sekmeye çift tıklayınca kapat", "Çift tıklama kapatır"),
    ("Geniş pencerelerde fare tekerleğiyle sekme değiştir", "Tekerlek sekme değiştirir"),
    ("Ctrl+1–9 ile sekmeler arasında geç", "Ctrl+1–9 sekme değiştirir"),
    ("Ctrl+9 son sekmeye geçsin", "Ctrl+9 hep son sekme"),
    ("Yeni sekmeleri çift bölmeyle aç", "Yeni sekmeler iki bölmeyle başlar"),
    ("\"Klasörde göster\" istekleri tek bölmede açılsın", "“Klasörde göster” için tek bölme"),
    ("Çift bölme kapanınca kapanan bölme", "Kapatınca giden bölme"),
    ("Çift bölmede her bölmenin yolu", "Klasörün yolu"),
    ("Çift bölmede her bölmenin Geri ve Yukarı düğmeleri", "Geri ve Yukarı"),
    ("Sekme başlığında iki klasör", "İki klasörün adı"),
    ("Sekmenin üzerine gelince öbür bölmenin klasörü", "Üzerine gelince öbür klasör"),
    ("Araç çubuğunun yüksekliği", "Yükseklik"),
    ("Araç çubuğu Ana Sayfa'da da kalsın", "Ana Sayfa'da da kalsın"),
    ("Dikey sekmeler", "Sekmelerin yeri"),
    ("Adres çubuğundan komut çalıştır", "Buradan komut çalıştır"),
    ("Yol çubuğunda sürücüye tıklayınca sürücü listesini aç", "Sürücüye tıklayınca tüm sürücüler"),
    ("Adres çubuğunda klasörlerin gerçek adları", "Klasörlerin diskteki adları"),
    ("Adres çubuğunda ok yerine eğik çizgi", "Ok yerine eğik çizgi"),
    ("Ayarlar", "Ayarlar düğmesi"),
    ("Projeler sekmelerini hatırlasın", "Sekmeler"),
    ("Projeler klasör görünümlerini hatırlasın", "Klasör görünümleri"),
    ("Sürüklenen yer imine yer açılsın", "Sürüklerken yer aç"),
    ("Dar kenar çubuğu (yalnızca simgeler)", "Yalnızca simgeler"),
    ("Kenar çubuğu satırları", "Satırlar"),
    ("Kenar çubuğunda simge boyutu", "Simge boyutu"),
    ("Kenar çubuğunda yazı boyutu", "Yazı boyutu"),
    ("Açık klasörü izle", "Ağaç açık klasörü izler"),
    ("Sürücülerin doluluk çubuğu", "Doluluk çubuğu"),
    ("Sürücü alanı sayıyla", "Sayıyla alan"),
    ("Boş alanı göster", "Boş alan"),
    ("Güvenle çıkar düğmesi", "Çıkarma düğmesi"),
    ("Sürücüleri liste olarak göster", "Liste olarak"),
    ("Son kullanılanlarda indirilen ve kopyalanan dosyalar", "Son kullanılanlarda indirilenler ve kopyalananlar"),
    ("Listenin başında üst klasör (..) satırı", "Üst klasör satırı (..)"),
    ("Diğer programların simge rozetleri", "Diğer uygulamaların rozetleri"),
    ("Seçerken onay kutularını göster", "Onay kutuları"),
    ("Dönüşümlü satır renkleri", "Her ikinci satırı gölgele"),
    ("Son değişiklikler ısı haritası", "Yaşa göre renk"),
    ("Isı haritası stili", "Yaş renginin yeri"),
    ("Isı haritası tarihi", "Yaş için kullanılan tarih"),
    ("Korunan işletim sistemi dosyaları da", "Sistem dosyaları"),
    ("Nokta ile başlayan dosyaları göster", "Nokta ile başlayan dosyalar"),
    ("Boyut sütununun birimi", "Boyut birimi"),
    ("Boş kalan genişliği Ad sütunu alsın", "Boş yer Ad sütununa"),
    ("Satır boyutu (Ayrıntılar)", "Satır yüksekliği"),
    ("Simge boyutu (Izgara)", "Simge boyutu"),
    ("Izgarada ad satırları", "Ad satırları"),
    ("Izgarada adın altında boyut", "Adın altında boyut"),
    ("Döşemeler satırı doldurur", "Satırı doldur"),
    ("Sütun görünümünü açılan klasörden başlat", "Açılan klasörden başla"),
    ("Boş yere tıklayınca sonraki sütunlar açık kalsın", "Boş yere tıklayınca sütunlar kalsın"),
    ("Sütun görünümünde klasör hiçbir şey seçilmeden açılsın", "Hiçbir şey seçmeden aç"),
    ("Azalan sırada", "Ters sıra"),
    ("Klasörler sıralamayla birlikte döner", "Ters sırada klasörler sona"),
    ("Daraltılan grupları hatırla", "Daraltılan gruplar öyle kalsın"),
    ("Her klasörde aynı düzen ve sıralama", "Her klasörde aynısı"),
    ("Ctrl+çift tıklamayla klasörü yeni sekmede aç", "Yeni sekmede açar"),
    ("Çift bölmede Ctrl+çift tıklamayla klasörü diğer bölmede aç", "İki bölmede öbür bölmeyi kullanır"),
    ("Boş alana çift tıklayınca üst klasöre çık", "Çift tık"),
    ("Orta tuşa tıklayınca üst klasöre çık", "Orta tuş"),
    ("Yukarı çıkınca önceki klasörü seç", "Çıkılan klasörü seçili bırak"),
    ("Satırın boş yerinden sürükleyince seçim kutusu çizilsin", "Satırın boş yerinden başlar"),
    ("Ayrıntılar'da seçim kutusu yalnızca sütunların içinden başlasın", "Yalnızca sütunlarda başlar"),
    ("Ayrıntılar'da yalnızca ad ve simge seçsin", "Yalnızca ad ve simge seçer"),
    ("Klasör boyutlarını hesapla", "Listede klasör boyutları"),
    ("Klasörlerde disk üzerindeki boyutu göster", "Diskteki boyut"),
    ("Tüm klasör boyutları için düğme", "Tüm boyutlar için düğme"),
    ("Üzerine gelince klasör boyutlarını hesapla", "Klasörün boyutu"),
    ("Üzerine gelince klasör içeriğini göster", "Klasörün içindekiler"),
    ("Klasör boyutu yalnızca istenince", "Önizlemede yalnızca istenince"),
    ("Klasör boyutlarını Everything'den al", "Boyutları Everything'den al"),
    ("Sürücüleri gruplara ayır", "Gruplara ayrılmış"),
    ("Ana sayfanın adı \"Bu bilgisayar\" olsun", "Ana sayfanın adı olsun"),
    ("Bu bilgisayar yerine Ana Sayfayı aç", "Yerine Ana Sayfa açılsın"),
    ("Gizli öğeleri göster", "Gizli öğeler"),
    ("Dosya uzantılarını göster", "Dosya uzantıları"),
    ("Kısayol uzantılarını gizle", "Kısayol uzantıları"),
    ("Kısayol oklarını gizle", "Kısayol okları"),
    ("Sıkışık öğeler", "Sıkışık"),
    ("Liste düzeninde de", "Liste düzeninde"),
    ("Klasörlerin küçük resimlerini gizle", "Klasörlerde"),
    ("Küçük resimlerde uygulamanın simgesi", "Uygulamanın simgesi"),
    ("Çok küçük resimlerin pikselleri keskin", "Çok küçük resimler keskin"),
    ("Küçük resim dosyaları gerçek boyutunda", "Küçük resimler gerçek boyutunda"),
];

/// The name a row of `sub` shows for the setting `title` (as shown elsewhere).
pub(crate) fn short(sub: Sub, title: &str) -> Option<&'static str> {
    if !arranged(sub) {
        return None;
    }
    SHORT.iter().find(|(long, _)| crate::i18n::t(long) == title).map(|(_, short)| crate::i18n::t(short))
}

/// The settings that hide something and stand among chips that show things: their chip is ticked while the thing is shown.
const HIDES: &[&str] = &["Kısayol uzantılarını gizle", "Kısayol oklarını gizle", "Klasörlerin küçük resimlerini gizle"];

pub(crate) fn hides(title: &str) -> bool {
    HIDES.iter().any(|t| crate::i18n::t(t) == title)
}

/// Whether the setting `title` of `sub` is a chip of its section.
pub(crate) fn is_chip(sub: Sub, title: &str) -> bool {
    groups_of(sub).any(|g| g.items.iter().any(|i| matches!(i, Chips(_, all) if all.iter().any(|t| crate::i18n::t(t) == title))))
}

/// The section the setting `title` of `sub` stands in.
pub(crate) fn key_of(sub: Sub, title: &str) -> Option<&'static str> {
    let all = of(cat_of(sub))?;
    let named = |g: &&Group| {
        fed_by(g, sub)
            && g.items.iter().any(|i| match i {
                Row(t) => crate::i18n::t(t) == title,
                Chips(_, all) => all.iter().any(|t| crate::i18n::t(t) == title),
                Head(_) => false,
            })
    };
    all.iter().find(named).or_else(|| all.iter().find(|g| g.rest.contains(&sub))).map(|g| g.key)
}

fn groups_of(sub: Sub) -> impl Iterator<Item = &'static Group> {
    of(cat_of(sub)).into_iter().flatten().filter(move |g| fed_by(g, sub))
}

/// The pages a section takes rows from: its own, those it holds the rest of, and the list's own two that share their views.
fn fed_by(g: &Group, sub: Sub) -> bool {
    let list = |s: Sub| matches!(s, Sub::FilesView | Sub::FilesLayout);
    g.sub == sub || g.rest.contains(&sub) || (list(g.sub) && list(sub))
}

// ---------------------------------------------------------------- rows that know their title

/// A row with the title of its setting, so that a page's rows can be put in another order than they were made in.
struct Titled {
    kind: Made,
    row: AnyElement,
}

enum Made {
    Row(SharedString),
    /// A heading of the page function: the table has its own.
    Heading,
    /// Rows that stood in one folding card.
    Many(Vec<AnyElement>),
}

pub(crate) fn titled(title: impl Into<SharedString>, row: AnyElement) -> AnyElement {
    Titled { kind: Made::Row(title.into()), row }.into_any_element()
}

pub(crate) fn heading(row: AnyElement) -> AnyElement {
    Titled { kind: Made::Heading, row }.into_any_element()
}

pub(crate) fn many(rows: Vec<AnyElement>) -> AnyElement {
    Titled { kind: Made::Many(rows), row: div().into_any_element() }.into_any_element()
}

pub(crate) fn title_of(row: &mut AnyElement) -> Option<SharedString> {
    match &row.downcast_mut::<Titled>()?.kind {
        Made::Row(title) => Some(title.clone()),
        _ => None,
    }
}

/// `wrap` around the row, which keeps its title.
pub(crate) fn keep_title(mut row: AnyElement, wrap: impl FnOnce(AnyElement) -> AnyElement) -> AnyElement {
    match title_of(&mut row) {
        Some(title) => titled(title, wrap(row)),
        None => wrap(row),
    }
}

impl Element for Titled {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.row.request_layout(window, cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.row.prepaint(window, cx);
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.row.paint(window, cx);
    }
}

/// The rows of a category's pages, taken out by title.
pub(crate) struct Rows(Vec<(Sub, Option<SharedString>, AnyElement)>);

impl Rows {
    /// `made`: each page's rows in the order they were made.
    pub(crate) fn new(made: Vec<(Sub, Vec<AnyElement>)>) -> Rows {
        let mut all = Vec::new();
        for (sub, rows) in made {
            for row in rows {
                flatten(sub, row, &mut all);
            }
        }
        Rows(all)
    }

    fn take(&mut self, group: &Group, title: &'static str) -> Option<AnyElement> {
        let title = crate::i18n::t(title);
        let at = self.0.iter().position(|(sub, t, _)| fed_by(group, *sub) && t.as_deref() == Some(title))?;
        Some(self.0.remove(at).2)
    }

    /// The rows of one section, as the table puts them. (`rest` of a page takes what no section names, so the sections are asked in
    /// two rounds: [`Rows::arrange`].)
    fn named(&mut self, p: &Palette, group: &Group) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let mut head: Option<&'static str> = None;
        for item in group.items {
            let made = match item {
                Head(text) => {
                    head = Some(text);
                    continue;
                }
                Row(title) => self.take(group, title),
                Chips(name, titles) => {
                    let chips: Vec<AnyElement> = titles.iter().filter_map(|t| self.take(group, t)).collect();
                    (!chips.is_empty()).then(|| chip_row(p, crate::i18n::t(name), chips))
                }
            };
            if let Some(row) = made {
                out.extend(head.take().map(|h| small_heading(p, crate::i18n::t(h))));
                out.push(row);
            }
        }
        out
    }

    /// Every section's rows, in the table's order.
    pub(crate) fn arrange(mut self, p: &Palette, groups: &[Group]) -> Vec<Vec<AnyElement>> {
        let mut out: Vec<Vec<AnyElement>> = groups.iter().map(|g| self.named(p, g)).collect();
        for (sub, _, row) in self.0 {
            let at = groups.iter().position(|g| g.rest.contains(&sub)).unwrap_or(groups.len() - 1);
            out[at].push(row);
        }
        out
    }
}

fn flatten(sub: Sub, mut row: AnyElement, out: &mut Vec<(Sub, Option<SharedString>, AnyElement)>) {
    let title = match row.downcast_mut::<Titled>().map(|t| &mut t.kind) {
        Some(Made::Heading) => return,
        Some(Made::Many(rows)) => {
            for row in std::mem::take(rows) {
                flatten(sub, row, out);
            }
            return;
        }
        Some(Made::Row(title)) => Some(title.clone()),
        None => None,
    };
    out.push((sub, title, row));
}

fn small_heading(p: &Palette, text: &str) -> AnyElement {
    crate::settings_panes::group_name(p, text.to_string()).w_full().px(px(INSET)).pt(space::LG).pb(space::XS).into_any_element()
}

/// Chips under one name.
fn chip_row(p: &Palette, name: &str, chips: Vec<AnyElement>) -> AnyElement {
    v_flex()
        .w_full()
        .px(px(INSET))
        .py(space::MD)
        .gap(space::SM)
        .child(crate::settings_panes::group_name(p, name.to_string()))
        .child(h_flex().w_full().flex_wrap().gap(space::SM).children(chips))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> &'static str {
        include_str!("settings_view.rs")
    }

    fn all() -> impl Iterator<Item = &'static Group> {
        TABS.iter().chain(FILES)
    }

    /// A renamed setting would fall out of its place unnoticed.
    #[test]
    fn every_title_of_the_table_is_drawn() {
        let page = page();
        let drawn = |t: &str| page.contains(&format!("\"{}\"", t.replace('"', "\\\"")));
        for g in all() {
            for item in g.items {
                match item {
                    Row(t) => assert!(drawn(t), "no page draws {t:?}"),
                    Chips(_, titles) => titles.iter().for_each(|t| assert!(drawn(t), "no page draws {t:?}")),
                    Head(_) => {}
                }
            }
        }
        for (long, _) in SHORT {
            assert!(drawn(long), "no page draws {long:?}");
        }
    }

    /// A chip that hides something says the opposite of its setting, so it needs a name of its own.
    #[test]
    fn a_chip_that_hides_is_named_after_what_is_shown() {
        for title in HIDES {
            assert!(all().any(|g| g.items.iter().any(|i| matches!(i, Chips(_, t) if t.contains(title)))), "{title:?} is no chip");
            assert!(SHORT.iter().any(|(long, _)| long == title), "{title:?} has no other name");
        }
    }

    #[test]
    fn every_text_of_the_table_has_its_english() {
        let english = |t: &str| crate::i18n_en::EN.iter().any(|(k, _)| *k == t);
        for g in all() {
            assert!(english(g.name), "{:?}", g.name);
            for item in g.items {
                if let Head(t) | Chips(t, _) = item {
                    assert!(english(t), "{t:?}");
                }
            }
        }
        for (_, short) in SHORT {
            assert!(english(short), "{short:?}");
        }
    }

    /// Each page's unnamed rows have one section to stand in, and each page has a section a link can lead to.
    #[test]
    fn no_page_loses_a_row() {
        for (cat, groups) in [(Cat::Tabs, TABS), (Cat::Files, FILES)] {
            for info in crate::settings_nav::SUBS.iter().filter(|i| i.cat == cat) {
                assert_eq!(groups.iter().filter(|g| g.rest.contains(&info.sub)).count(), 1, "{:?}", info.sub);
                assert!(groups.iter().any(|g| g.sub == info.sub), "{:?}", info.sub);
            }
        }
    }

    #[test]
    fn rows_are_put_in_the_tables_order_and_the_rest_stays() {
        let p = Palette::dark();
        let row = |t: &str| titled(t.to_string(), div().into_any_element());
        let t = crate::i18n::t;
        let made = vec![
            (Sub::Tabs, vec![heading(div().into_any_element()), row(t("Son sekme kapatılınca")), row("not in the table"), row(t("Yeni sekme şunu açar"))]),
            (Sub::AppearanceHome, vec![many(vec![row(t("Sürücüler")), row(t("Etiketler"))])]),
        ];
        let rows = Rows::new(made);
        assert_eq!(rows.0.len(), 5);
        let out = rows.arrange(&p, TABS);
        let at = |key: &str| &out[TABS.iter().position(|g| g.key == key).unwrap()];
        assert_eq!((at("tabs-new").len(), at("tabs-closing").len(), at("tabs-look").len()), (1, 1, 1));
        // (two chips under one name)
        assert_eq!(at("tabs-home").len(), 1);
        assert!(at("tabs-sidebar").is_empty());
    }
}
