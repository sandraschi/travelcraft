//! TravelCraft Internationalization (i18n) Engine.
//!
//! Follows the fleet standard: typed locale enums, zero-panic string lookups,
//! multi-language translations (EN, DE, FR, ES, JA, KO, ZH),
//! and cultural Baedeker guide terminology localization.
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::unimplemented)]
#![deny(clippy::todo)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppLocale {
    #[default]
    En, // English (Global Default)
    De, // German (Austrian / Baedeker heritage native)
    Fr, // French
    Es, // Spanish
    Ja, // Japanese (Tokaido / Edo heritage native)
    Ko, // Korean
    Zh, // Chinese
}

impl AppLocale {
    pub fn all() -> &'static [AppLocale] {
        &[
            AppLocale::En,
            AppLocale::De,
            AppLocale::Fr,
            AppLocale::Es,
            AppLocale::Ja,
            AppLocale::Ko,
            AppLocale::Zh,
        ]
    }

    pub fn code(&self) -> &'static str {
        match self {
            AppLocale::En => "en",
            AppLocale::De => "de",
            AppLocale::Fr => "fr",
            AppLocale::Es => "es",
            AppLocale::Ja => "ja",
            AppLocale::Ko => "ko",
            AppLocale::Zh => "zh",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "de" => AppLocale::De,
            "fr" => AppLocale::Fr,
            "es" => AppLocale::Es,
            "ja" => AppLocale::Ja,
            "ko" => AppLocale::Ko,
            "zh" => AppLocale::Zh,
            _ => AppLocale::En,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            AppLocale::En => "English (US/UK)",
            AppLocale::De => "Deutsch (DE/AT/CH)",
            AppLocale::Fr => "Français (FR)",
            AppLocale::Es => "Español (ES/LATAM)",
            AppLocale::Ja => "日本語 (JA)",
            AppLocale::Ko => "한국어 (KO)",
            AppLocale::Zh => "中文 (ZH)",
        }
    }

    pub fn flag(&self) -> &'static str {
        match self {
            AppLocale::En => "🇬🇧",
            AppLocale::De => "🇩🇪",
            AppLocale::Fr => "🇫🇷",
            AppLocale::Es => "🇪🇸",
            AppLocale::Ja => "🇯🇵",
            AppLocale::Ko => "🇰🇷",
            AppLocale::Zh => "🇨🇳",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum I18nKey {
    // Navigation Tabs
    TabCityMap,
    TabKanban,
    TabCartridges,
    TabNotebook,
    TabChronoMap,
    TabWaypointDetail,
    TabSensoryAtmosphere,
    TabRoutePlanner,
    TabItineraries,
    TabSightLens,
    TabSightChat,
    TabJournal,
    TabTransit,
    TabNearby,
    TabVirtualTravel,
    TabTransmigrate500,
    TabSettings,

    // Top Menu Bar
    MenuFile,
    MenuEdit,
    MenuView,
    MenuInsert,
    MenuModify,
    MenuCommands,
    MenuWindow,
    MenuHelp,

    // View Toggles & Sidebar Sections
    ViewShowSidebar,
    ViewShowTabBar,
    ViewSkin,
    SidebarEdition,
    SidebarExplore,
    SidebarWaypoints,
    SidebarKnowledge,

    // Country Editions
    EditionJapan,
    EditionAustria,

    // Actions & Common
    ActionOptimizeRoute,
    ActionAddJournal,
    ActionIdentifySight,
    ActionSendChat,
    StatusReady,
}

pub fn t(key: I18nKey, locale: AppLocale) -> &'static str {
    match (key, locale) {
        // Navigation Tabs
        (I18nKey::TabChronoMap, AppLocale::En) => "🗺️ Chrono-Cartography",
        (I18nKey::TabChronoMap, AppLocale::De) => "🗺️ Chrono-Kartographie",
        (I18nKey::TabChronoMap, AppLocale::Fr) => "🗺️ Chrono-Cartographie",
        (I18nKey::TabChronoMap, AppLocale::Es) => "🗺️ Crono-Cartografía",
        (I18nKey::TabChronoMap, AppLocale::Ja) => "🗺️ 歴史地図 (クロノマップ)",
        (I18nKey::TabChronoMap, AppLocale::Ko) => "🗺️ 연대기 지도",
        (I18nKey::TabChronoMap, AppLocale::Zh) => "🗺️ 历史纪元时空地图",

        (I18nKey::TabWaypointDetail, AppLocale::En) => "📍 Waypoint Dossier",
        (I18nKey::TabWaypointDetail, AppLocale::De) => "📍 Wegpunkt-Dossier",
        (I18nKey::TabWaypointDetail, AppLocale::Fr) => "📍 Dossier d'étape",
        (I18nKey::TabWaypointDetail, AppLocale::Es) => "📍 Expediente de punto",
        (I18nKey::TabWaypointDetail, AppLocale::Ja) => "📍 宿場・名所詳細",
        (I18nKey::TabWaypointDetail, AppLocale::Ko) => "📍 경유지 상세정보",
        (I18nKey::TabWaypointDetail, AppLocale::Zh) => "📍 地标档案详情",

        (I18nKey::TabSensoryAtmosphere, AppLocale::En) => "🌿 Sensory Atmosphere",
        (I18nKey::TabSensoryAtmosphere, AppLocale::De) => "🌿 Sensorische Atmosphäre",
        (I18nKey::TabSensoryAtmosphere, AppLocale::Fr) => "🌿 Atmosphère sensorielle",
        (I18nKey::TabSensoryAtmosphere, AppLocale::Es) => "🌿 Atmósfera sensorial",
        (I18nKey::TabSensoryAtmosphere, AppLocale::Ja) => "🌿 五感の風情・情景",
        (I18nKey::TabSensoryAtmosphere, AppLocale::Ko) => "🌿 오감 분위기",
        (I18nKey::TabSensoryAtmosphere, AppLocale::Zh) => "🌿 感官风土与氛围",

        (I18nKey::TabRoutePlanner, AppLocale::En) => "🧭 Route Optimizer",
        (I18nKey::TabRoutePlanner, AppLocale::De) => "🧭 Routenplaner",
        (I18nKey::TabRoutePlanner, AppLocale::Fr) => "🧭 Optimiseur d'itinéraire",
        (I18nKey::TabRoutePlanner, AppLocale::Es) => "🧭 Optimizador de rutas",
        (I18nKey::TabRoutePlanner, AppLocale::Ja) => "🧭 街道ルート最適化",
        (I18nKey::TabRoutePlanner, AppLocale::Ko) => "🧭 경로 최적화",
        (I18nKey::TabRoutePlanner, AppLocale::Zh) => "🧭 路线规划优化器",

        (I18nKey::TabItineraries, AppLocale::En) => "📅 Curated Itineraries",
        (I18nKey::TabItineraries, AppLocale::De) => "📅 Reisepläne",
        (I18nKey::TabItineraries, AppLocale::Fr) => "📅 Itinéraires recommandés",
        (I18nKey::TabItineraries, AppLocale::Es) => "📅 Itinerarios seleccionados",
        (I18nKey::TabItineraries, AppLocale::Ja) => "📅 厳選日程プラン",
        (I18nKey::TabItineraries, AppLocale::Ko) => "📅 추천 여행 일정",
        (I18nKey::TabItineraries, AppLocale::Zh) => "📅 经典行程规划",

        (I18nKey::TabSightLens, AppLocale::En) => "📷 SightLens AI",
        (I18nKey::TabSightLens, AppLocale::De) => "📷 SightLens KI",
        (I18nKey::TabSightLens, AppLocale::Fr) => "📷 SightLens IA",
        (I18nKey::TabSightLens, AppLocale::Es) => "📷 SightLens IA",
        (I18nKey::TabSightLens, AppLocale::Ja) => "📷 SightLens 史跡認識",
        (I18nKey::TabSightLens, AppLocale::Ko) => "📷 SightLens AI 인식",
        (I18nKey::TabSightLens, AppLocale::Zh) => "📷 SightLens 视觉识别",

        (I18nKey::TabSightChat, AppLocale::En) => "💬 Voice Chat",
        (I18nKey::TabSightChat, AppLocale::De) => "💬 Sprach-Chat",
        (I18nKey::TabSightChat, AppLocale::Fr) => "💬 Guide vocal",
        (I18nKey::TabSightChat, AppLocale::Es) => "💬 Chat de voz",
        (I18nKey::TabSightChat, AppLocale::Ja) => "💬 ベデカー音声案内",
        (I18nKey::TabSightChat, AppLocale::Ko) => "💬 베데커 음성 안내",
        (I18nKey::TabSightChat, AppLocale::Zh) => "💬 贝德克智能导游问答",

        (I18nKey::TabJournal, AppLocale::En) => "📖 Travel Journal",
        (I18nKey::TabJournal, AppLocale::De) => "📖 Reisetagebuch",
        (I18nKey::TabJournal, AppLocale::Fr) => "📖 Journal de voyage",
        (I18nKey::TabJournal, AppLocale::Es) => "📖 Diario de viaje",
        (I18nKey::TabJournal, AppLocale::Ja) => "📖 旅日記・紀行文",
        (I18nKey::TabJournal, AppLocale::Ko) => "📖 여행 일지",
        (I18nKey::TabJournal, AppLocale::Zh) => "📖 游记手账",

        (I18nKey::TabTransit, AppLocale::En) => "Transit",
        (I18nKey::TabTransit, AppLocale::De) => "Verkehr",
        (I18nKey::TabTransit, AppLocale::Fr) => "Transports",
        (I18nKey::TabTransit, AppLocale::Es) => "Transporte",
        (I18nKey::TabTransit, AppLocale::Ja) => "交通",
        (I18nKey::TabTransit, AppLocale::Ko) => "교통",
        (I18nKey::TabTransit, AppLocale::Zh) => "交通",

        // Country Editions
        (I18nKey::EditionJapan, AppLocale::En) => "🇯🇵 Japan (Tokaido Edo-2030)",
        (I18nKey::EditionJapan, AppLocale::De) => "🇯🇵 Japan (Tokaido Edo-2030)",
        (I18nKey::EditionJapan, AppLocale::Fr) => "🇯🇵 Japon (Tokaido Edo-2030)",
        (I18nKey::EditionJapan, AppLocale::Es) => "🇯🇵 Japón (Tokaido Edo-2030)",
        (I18nKey::EditionJapan, AppLocale::Ja) => "🇯🇵 日本 (東海道五十三次 江戸〜現代)",
        (I18nKey::EditionJapan, AppLocale::Ko) => "🇯🇵 일본 (토카이도 에도~현대)",
        (I18nKey::EditionJapan, AppLocale::Zh) => "🇯🇵 日本 (东海道五十三次 江户至现代)",

        (I18nKey::EditionAustria, AppLocale::En) => "🇦🇹 Austria (Habsburg Imperial)",
        (I18nKey::EditionAustria, AppLocale::De) => "🇦🇹 Österreich (Habsburger Kaiserreich)",
        (I18nKey::EditionAustria, AppLocale::Fr) => "🇦🇹 Autriche (Empire des Habsbourg)",
        (I18nKey::EditionAustria, AppLocale::Es) => "🇦🇹 Austria (Imperio de los Habsburgo)",
        (I18nKey::EditionAustria, AppLocale::Ja) => "🇦🇹 オーストリア (ハプスブルク帝国)",
        (I18nKey::EditionAustria, AppLocale::Ko) => "🇦🇹 오스트리아 (합스부르크 제국)",
        (I18nKey::EditionAustria, AppLocale::Zh) => "🇦🇹 奥地利 (哈布斯堡帝国与阿尔卑斯)",

        // Actions
        (I18nKey::ActionOptimizeRoute, AppLocale::En) => "Calculate Optimal Geodesic Path",
        (I18nKey::ActionOptimizeRoute, AppLocale::De) => "Optimale geodätische Route berechnen",
        (I18nKey::ActionOptimizeRoute, AppLocale::Fr) => "Calculer le trajet géodésique optimal",
        (I18nKey::ActionOptimizeRoute, AppLocale::Es) => "Calcular ruta geodésica óptima",
        (I18nKey::ActionOptimizeRoute, AppLocale::Ja) => "最適測地線ルートを計算",
        (I18nKey::ActionOptimizeRoute, AppLocale::Ko) => "최적 측지선 경로 계산",
        (I18nKey::ActionOptimizeRoute, AppLocale::Zh) => "计算最优大圆测地线路径",

        (I18nKey::ActionAddJournal, AppLocale::En) => "Save Journal Entry",
        (I18nKey::ActionAddJournal, AppLocale::De) => "Tagebucheintrag speichern",
        (I18nKey::ActionAddJournal, AppLocale::Fr) => "Enregistrer l'entrée",
        (I18nKey::ActionAddJournal, AppLocale::Es) => "Guardar entrada del diario",
        (I18nKey::ActionAddJournal, AppLocale::Ja) => "日記を保存",
        (I18nKey::ActionAddJournal, AppLocale::Ko) => "일지 저장",
        (I18nKey::ActionAddJournal, AppLocale::Zh) => "保存游记记录",

        (I18nKey::ActionIdentifySight, AppLocale::En) => "Identify Sight / Artwork",
        (I18nKey::ActionIdentifySight, AppLocale::De) => {
            "Sehenswürdigkeit / Kunstwerk identifizieren"
        }
        (I18nKey::ActionIdentifySight, AppLocale::Fr) => "Identifier le monument / l'œuvre",
        (I18nKey::ActionIdentifySight, AppLocale::Es) => "Identificar monumento u obra de arte",
        (I18nKey::ActionIdentifySight, AppLocale::Ja) => "史跡・美術品をAI照合",
        (I18nKey::ActionIdentifySight, AppLocale::Ko) => "명소 / 예술작품 식별",
        (I18nKey::ActionIdentifySight, AppLocale::Zh) => "识别名胜古迹 / 艺术杰作",

        (I18nKey::ActionSendChat, AppLocale::En) => "Ask the guide",
        (I18nKey::ActionSendChat, AppLocale::De) => "Reiseführer fragen",
        (I18nKey::ActionSendChat, AppLocale::Fr) => "Demander au guide",
        (I18nKey::ActionSendChat, AppLocale::Es) => "Preguntar al guía",
        (I18nKey::ActionSendChat, AppLocale::Ja) => "ベデカーに尋ねる",
        (I18nKey::ActionSendChat, AppLocale::Ko) => "베데커 가이드에게 질문",
        (I18nKey::ActionSendChat, AppLocale::Zh) => "向贝德克向导提问",

        (I18nKey::StatusReady, AppLocale::En) => "Chrono-Cartography Ready",
        (I18nKey::StatusReady, AppLocale::De) => "Chrono-Kartographie bereit",
        (I18nKey::StatusReady, AppLocale::Fr) => "Chrono-Cartographie prête",
        (I18nKey::StatusReady, AppLocale::Es) => "Crono-Cartografía lista",
        (I18nKey::StatusReady, AppLocale::Ja) => "ベデカー2030 歴史地図 準備完了",
        (I18nKey::StatusReady, AppLocale::Ko) => "연대기 지도 준비완료",
        (I18nKey::StatusReady, AppLocale::Zh) => "时空地图系统就绪",

        // Additional Navigation Tabs
        (I18nKey::TabCityMap, AppLocale::En) => "Street Map",
        (I18nKey::TabCityMap, AppLocale::De) => "Stadtplan",
        (I18nKey::TabCityMap, AppLocale::Fr) => "Plan de ville",
        (I18nKey::TabCityMap, AppLocale::Es) => "Mapa urbano",
        (I18nKey::TabCityMap, AppLocale::Ja) => "市街地図",
        (I18nKey::TabCityMap, AppLocale::Ko) => "시가지 지도",
        (I18nKey::TabCityMap, AppLocale::Zh) => "城市街道图",

        (I18nKey::TabKanban, AppLocale::En) => "Trip Board",
        (I18nKey::TabKanban, AppLocale::De) => "Reise-Board",
        (I18nKey::TabKanban, AppLocale::Fr) => "Tableau voyage",
        (I18nKey::TabKanban, AppLocale::Es) => "Tablero viaje",
        (I18nKey::TabKanban, AppLocale::Ja) => "旅ボード",
        (I18nKey::TabKanban, AppLocale::Ko) => "여행 보드",
        (I18nKey::TabKanban, AppLocale::Zh) => "行程看板",

        (I18nKey::TabCartridges, AppLocale::En) => "Cartridges",
        (I18nKey::TabCartridges, AppLocale::De) => "Reisepakete",
        (I18nKey::TabCartridges, AppLocale::Fr) => "Guides",
        (I18nKey::TabCartridges, AppLocale::Es) => "Guías",
        (I18nKey::TabCartridges, AppLocale::Ja) => "ガイドパック",
        (I18nKey::TabCartridges, AppLocale::Ko) => "가이드 팩",
        (I18nKey::TabCartridges, AppLocale::Zh) => "离线指南包",

        (I18nKey::TabNotebook, AppLocale::En) => "Notebook",
        (I18nKey::TabNotebook, AppLocale::De) => "Notizbuch",
        (I18nKey::TabNotebook, AppLocale::Fr) => "Carnet",
        (I18nKey::TabNotebook, AppLocale::Es) => "Cuaderno",
        (I18nKey::TabNotebook, AppLocale::Ja) => "ノート",
        (I18nKey::TabNotebook, AppLocale::Ko) => "노트북",
        (I18nKey::TabNotebook, AppLocale::Zh) => "旅行笔记",

        (I18nKey::TabNearby, AppLocale::En) => "Nearby",
        (I18nKey::TabNearby, AppLocale::De) => "In der Nähe",
        (I18nKey::TabNearby, AppLocale::Fr) => "À proximité",
        (I18nKey::TabNearby, AppLocale::Es) => "Cerca",
        (I18nKey::TabNearby, AppLocale::Ja) => "周辺スポット",
        (I18nKey::TabNearby, AppLocale::Ko) => "주변 장소",
        (I18nKey::TabNearby, AppLocale::Zh) => "附近地点",

        (I18nKey::TabVirtualTravel, AppLocale::En) => "Virtual Travel",
        (I18nKey::TabVirtualTravel, AppLocale::De) => "Virtuelle Reise",
        (I18nKey::TabVirtualTravel, AppLocale::Fr) => "Voyage virtuel",
        (I18nKey::TabVirtualTravel, AppLocale::Es) => "Viaje virtual",
        (I18nKey::TabVirtualTravel, AppLocale::Ja) => "バーチャル旅行",
        (I18nKey::TabVirtualTravel, AppLocale::Ko) => "가상 여행",
        (I18nKey::TabVirtualTravel, AppLocale::Zh) => "虚拟旅行",

        (I18nKey::TabTransmigrate500, AppLocale::En) => "500 Places",
        (I18nKey::TabTransmigrate500, AppLocale::De) => "500 Orte",
        (I18nKey::TabTransmigrate500, AppLocale::Fr) => "500 Lieux",
        (I18nKey::TabTransmigrate500, AppLocale::Es) => "500 Lugares",
        (I18nKey::TabTransmigrate500, AppLocale::Ja) => "世界の500選",
        (I18nKey::TabTransmigrate500, AppLocale::Ko) => "세계 500대 명소",
        (I18nKey::TabTransmigrate500, AppLocale::Zh) => "500大必去之地",

        (I18nKey::TabSettings, AppLocale::En) => "LLM & Settings",
        (I18nKey::TabSettings, AppLocale::De) => "LLM & Einstellungen",
        (I18nKey::TabSettings, AppLocale::Fr) => "LLM & Paramètres",
        (I18nKey::TabSettings, AppLocale::Es) => "LLM y Ajustes",
        (I18nKey::TabSettings, AppLocale::Ja) => "LLMと設定",
        (I18nKey::TabSettings, AppLocale::Ko) => "LLM 및 설정",
        (I18nKey::TabSettings, AppLocale::Zh) => "LLM与设置",

        // Menus
        (I18nKey::MenuFile, AppLocale::En) => "File",
        (I18nKey::MenuFile, AppLocale::De) => "Datei",
        (I18nKey::MenuFile, AppLocale::Fr) => "Fichier",
        (I18nKey::MenuFile, AppLocale::Es) => "Archivo",
        (I18nKey::MenuFile, AppLocale::Ja) => "ファイル",
        (I18nKey::MenuFile, AppLocale::Ko) => "파일",
        (I18nKey::MenuFile, AppLocale::Zh) => "文件",

        (I18nKey::MenuEdit, AppLocale::En) => "Edit",
        (I18nKey::MenuEdit, AppLocale::De) => "Bearbeiten",
        (I18nKey::MenuEdit, AppLocale::Fr) => "Édition",
        (I18nKey::MenuEdit, AppLocale::Es) => "Editar",
        (I18nKey::MenuEdit, AppLocale::Ja) => "編集",
        (I18nKey::MenuEdit, AppLocale::Ko) => "편집",
        (I18nKey::MenuEdit, AppLocale::Zh) => "编辑",

        (I18nKey::MenuView, AppLocale::En) => "View",
        (I18nKey::MenuView, AppLocale::De) => "Ansicht",
        (I18nKey::MenuView, AppLocale::Fr) => "Affichage",
        (I18nKey::MenuView, AppLocale::Es) => "Ver",
        (I18nKey::MenuView, AppLocale::Ja) => "表示",
        (I18nKey::MenuView, AppLocale::Ko) => "보기",
        (I18nKey::MenuView, AppLocale::Zh) => "视图",

        (I18nKey::MenuInsert, AppLocale::En) => "Insert",
        (I18nKey::MenuInsert, AppLocale::De) => "Einfügen",
        (I18nKey::MenuInsert, AppLocale::Fr) => "Insérer",
        (I18nKey::MenuInsert, AppLocale::Es) => "Insertar",
        (I18nKey::MenuInsert, AppLocale::Ja) => "挿入",
        (I18nKey::MenuInsert, AppLocale::Ko) => "삽입",
        (I18nKey::MenuInsert, AppLocale::Zh) => "插入",

        (I18nKey::MenuModify, AppLocale::En) => "Modify",
        (I18nKey::MenuModify, AppLocale::De) => "Anpassen",
        (I18nKey::MenuModify, AppLocale::Fr) => "Modifier",
        (I18nKey::MenuModify, AppLocale::Es) => "Modificar",
        (I18nKey::MenuModify, AppLocale::Ja) => "変更",
        (I18nKey::MenuModify, AppLocale::Ko) => "수정",
        (I18nKey::MenuModify, AppLocale::Zh) => "修改",

        (I18nKey::MenuCommands, AppLocale::En) => "Commands",
        (I18nKey::MenuCommands, AppLocale::De) => "Befehle",
        (I18nKey::MenuCommands, AppLocale::Fr) => "Commandes",
        (I18nKey::MenuCommands, AppLocale::Es) => "Comandos",
        (I18nKey::MenuCommands, AppLocale::Ja) => "コマンド",
        (I18nKey::MenuCommands, AppLocale::Ko) => "명령",
        (I18nKey::MenuCommands, AppLocale::Zh) => "命令",

        (I18nKey::MenuWindow, AppLocale::En) => "Window",
        (I18nKey::MenuWindow, AppLocale::De) => "Fenster",
        (I18nKey::MenuWindow, AppLocale::Fr) => "Fenêtre",
        (I18nKey::MenuWindow, AppLocale::Es) => "Ventana",
        (I18nKey::MenuWindow, AppLocale::Ja) => "ウィンドウ",
        (I18nKey::MenuWindow, AppLocale::Ko) => "창",
        (I18nKey::MenuWindow, AppLocale::Zh) => "窗口",

        (I18nKey::MenuHelp, AppLocale::En) => "Help",
        (I18nKey::MenuHelp, AppLocale::De) => "Hilfe",
        (I18nKey::MenuHelp, AppLocale::Fr) => "Aide",
        (I18nKey::MenuHelp, AppLocale::Es) => "Ayuda",
        (I18nKey::MenuHelp, AppLocale::Ja) => "ヘルプ",
        (I18nKey::MenuHelp, AppLocale::Ko) => "도움말",
        (I18nKey::MenuHelp, AppLocale::Zh) => "帮助",

        // View Toggles & Sidebar Sections
        (I18nKey::ViewShowSidebar, AppLocale::En) => "Show Sidebar (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::De) => "Seitenleiste anzeigen (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::Fr) => "Afficher la barre latérale (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::Es) => "Mostrar barra lateral (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::Ja) => "サイドバーを表示 (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::Ko) => "사이드바 표시 (Ctrl+Shift+B)",
        (I18nKey::ViewShowSidebar, AppLocale::Zh) => "显示侧边栏 (Ctrl+Shift+B)",

        (I18nKey::ViewShowTabBar, AppLocale::En) => "Show Top Tab Bar (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::De) => "Obere Tab-Leiste anzeigen (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::Fr) => "Afficher la barre d'onglets (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::Es) => "Mostrar barra de pestañas (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::Ja) => "上部タブバーを表示 (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::Ko) => "상단 탭 바 표시 (Ctrl+B)",
        (I18nKey::ViewShowTabBar, AppLocale::Zh) => "显示顶部标签栏 (Ctrl+B)",

        (I18nKey::ViewSkin, AppLocale::En) => "Skin / Theme",
        (I18nKey::ViewSkin, AppLocale::De) => "Design / Theme",
        (I18nKey::ViewSkin, AppLocale::Fr) => "Thème / Apparence",
        (I18nKey::ViewSkin, AppLocale::Es) => "Tema / Estilo",
        (I18nKey::ViewSkin, AppLocale::Ja) => "スキン / テーマ",
        (I18nKey::ViewSkin, AppLocale::Ko) => "스킨 / 테마",
        (I18nKey::ViewSkin, AppLocale::Zh) => "皮肤 / 主题",

        (I18nKey::SidebarEdition, AppLocale::En) => "Country Edition",
        (I18nKey::SidebarEdition, AppLocale::De) => "Länder-Edition",
        (I18nKey::SidebarEdition, AppLocale::Fr) => "Édition Pays",
        (I18nKey::SidebarEdition, AppLocale::Es) => "Edición de País",
        (I18nKey::SidebarEdition, AppLocale::Ja) => "国別エディション",
        (I18nKey::SidebarEdition, AppLocale::Ko) => "국가 에디션",
        (I18nKey::SidebarEdition, AppLocale::Zh) => "国家版本",

        (I18nKey::SidebarExplore, AppLocale::En) => "Virtual Travel & 500 Places",
        (I18nKey::SidebarExplore, AppLocale::De) => "Virtuelle Reise & 500 Orte",
        (I18nKey::SidebarExplore, AppLocale::Fr) => "Voyage virtuel & 500 Lieux",
        (I18nKey::SidebarExplore, AppLocale::Es) => "Viaje virtual y 500 Lugares",
        (I18nKey::SidebarExplore, AppLocale::Ja) => "バーチャル旅行と500選",
        (I18nKey::SidebarExplore, AppLocale::Ko) => "가상 여행 및 500대 명소",
        (I18nKey::SidebarExplore, AppLocale::Zh) => "虚拟旅行与500大必去之地",

        (I18nKey::SidebarWaypoints, AppLocale::En) => "Chrono-Waypoints & Path",
        (I18nKey::SidebarWaypoints, AppLocale::De) => "Chrono-Wegpunkte & Route",
        (I18nKey::SidebarWaypoints, AppLocale::Fr) => "Étapes chronologiques",
        (I18nKey::SidebarWaypoints, AppLocale::Es) => "Puntos cronológicos",
        (I18nKey::SidebarWaypoints, AppLocale::Ja) => "歴史ウェイポイント",
        (I18nKey::SidebarWaypoints, AppLocale::Ko) => "연대기 경유지",
        (I18nKey::SidebarWaypoints, AppLocale::Zh) => "历史纪元地标",

        (I18nKey::SidebarKnowledge, AppLocale::En) => "Knowledge Tree & Local Intel",
        (I18nKey::SidebarKnowledge, AppLocale::De) => "Wissensbaum & Lokale Tipps",
        (I18nKey::SidebarKnowledge, AppLocale::Fr) => "Arbre de connaissances",
        (I18nKey::SidebarKnowledge, AppLocale::Es) => "Árbol de conocimiento",
        (I18nKey::SidebarKnowledge, AppLocale::Ja) => "ナレッジツリー",
        (I18nKey::SidebarKnowledge, AppLocale::Ko) => "지식 트리 및 현지 정보",
        (I18nKey::SidebarKnowledge, AppLocale::Zh) => "知识树与本地攻略",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_travelcraft_i18n_locales() {
        assert_eq!(AppLocale::all().len(), 7);
        for loc in AppLocale::all() {
            assert!(!loc.code().is_empty());
            assert!(!loc.display_name().is_empty());
            assert!(!loc.flag().is_empty());
            assert!(!t(I18nKey::TabChronoMap, *loc).is_empty());
            assert!(!t(I18nKey::TabWaypointDetail, *loc).is_empty());
            assert!(!t(I18nKey::TabSensoryAtmosphere, *loc).is_empty());
            assert!(!t(I18nKey::TabRoutePlanner, *loc).is_empty());
            assert!(!t(I18nKey::TabItineraries, *loc).is_empty());
            assert!(!t(I18nKey::TabSightLens, *loc).is_empty());
            assert!(!t(I18nKey::TabSightChat, *loc).is_empty());
            assert!(!t(I18nKey::TabJournal, *loc).is_empty());
            assert!(!t(I18nKey::TabTransit, *loc).is_empty());
            assert!(!t(I18nKey::StatusReady, *loc).is_empty());
        }
    }
}
