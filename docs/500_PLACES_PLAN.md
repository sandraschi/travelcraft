# 500 Places You Must See Before You Transmigrate - Curatorial Plan

## Concept

A permanent, offline-first bucket list and virtual teleportation atlas inside TravelCraft:
**500 Places You Must See Before You Transmigrate**. Every entry carries verified WGS84
coordinates, a default Street View heading/pitch, a thematic wing, a Wikipedia slug for
photos and deeper reading, and a concise curatorial note explaining *why this exact vantage
point belongs on the list*.

Every place integrates directly with TravelCraft's Virtual Travel ("Wander") viewer (native
`egui` + optional Pico WebXR browser mode), starring, 1-5 ranking, and personal notes.

---

## Taxonomy: 10 Wings x 50 Places = 500

| # | Wing | Target | Wave 1 Stocked | Signature Anchors |
|---|---|---:|---:|---|
| 1 | Sensational Interiors & Sacred Halls | 50 | 8 | Versailles Hall of Mirrors, Sainte-Chapelle, Admont Abbey Library, Hagia Sophia, Sistine Chapel, Alhambra, Nasir ol-Molk, Sagrada Familia |
| 2 | Active Volcanoes & Caldera Rim Views | 50 | 8 | Mount Fuji Crater Rim, Mount Etna, Kilauea Halema'uma'u, Mount Bromo, Stromboli, Santorini Caldera, Mount Aso, Mount Vesuvius |
| 3 | High Peaks, Summits & Alpine Panoramas | 50 | 6 | Grossglockner Summit / Kaiser-Franz-Josefs-Hohe, Matterhorn Gornergrat, Aiguille du Midi, Tre Cime di Lavaredo, Torres del Paine, Everest Kala Patthar |
| 4 | Lost Cities, Megaliths & Ancient Wonders | 50 | 7 | Angkor Wat, Machu Picchu, Petra Al-Khazneh, Great Pyramids of Giza, Colosseum, Acropolis of Athens, Borobudur |
| 5 | Palaces, Castles & Imperial Strongholds | 50 | 5 | Neuschwanstein, Schonbrunn, Himeji Castle, Mont-Saint-Michel, Potala Palace |
| 6 | Canyons, Waterfalls & Extreme Earth | 50 | 6 | Grand Canyon Mather Point, Iguazu Falls Devil's Throat, Victoria Falls, Salar de Uyuni, Plitvice Lakes, Zhangjiajie |
| 7 | Iconic Streets, Squares & Living Cities | 50 | 5 | Piazza San Marco, Shibuya Crossing, Stephansplatz Vienna, Hallstatt Village Viewpoint, Gion Kyoto |
| 8 | Temples, Monasteries & Cliffside Sanctuaries | 50 | 5 | Fushimi Inari Taisha, Meteora Monasteries, Paro Taktsang (Tiger's Nest), Kiyomizu-dera, Lalibela |
| 9 | Libraries, Opera Houses & Architectural Marvels | 50 | 5 | Austrian National Library State Hall, Royal Portuguese Reading Room, Sydney Opera House, Fallingwater, Taj Mahal |
| 10 | Edge of the World: Deserts, Glaciers & Polar Skies | 50 | 5 | Wadi Rum, Perito Moreno Glacier, Jokulsarlon, Namib Deadvlei, Atacama Valle de la Luna |
| **Total** | | **500** | **60** | |

---

## Stocking Roadmap (AI-Curated Waves)

- **Wave 1 (Initial Run - 60 places, shipped now)**: All 10 wings anchored with verified
  coordinates, headings, pitch, Wikipedia titles, and curatorial descriptions in
  `crates/travelcraft-baedeker/assets/transmigrate_500.json`.
- **Wave 2 (61 -> 170)**: Expand Wings 1, 2, and 3 (Sensational Interiors, Active Volcanoes
  & Calderas, High Peaks & Alpine) to 20+ entries each, prioritizing indoor Google Street
  View photospheres and high-altitude 360 panoramas.
- **Wave 3 (171 -> 300)**: Expand Wings 4, 5, 6, and 8 (Lost Cities, Palaces, Extreme Earth,
  Cliffside Sanctuaries) with regional balance across Asia, Africa, South America, and Oceania.
- **Wave 4 (301 -> 420)**: Expand Wings 7, 9, and 10 (Iconic Streets, Libraries/Opera/Modern
  Architecture, Polar/Desert Extremes).
- **Wave 5 (421 -> 500)**: Final curatorial polish, deduplication check, automated coordinate
  sanity test (valid WGS84, no duplicate ids, no duplicate coords within 100 m), and optional
  Street View coverage verification pass.

## Quality Floor for Every Entry

1. Exact verified `(lat, lon)` at the actual vantage point (e.g. Grossglockner summit ridge /
   Kaiser-Franz-Josefs-Hohe overlook, not a generic town centroid).
2. Explicit `heading`, `pitch`, and `fov` tailored to the view (e.g. pitched upward `+18 deg`
   for Sagrada Familia nave, pitched down `-8 deg` for Grand Canyon / volcano calderas).
3. Concise 1-2 sentence curatorial note written in ASCII (no em dashes, no marketing fluff).
4. Valid `wiki_title` for keyless Wikimedia Commons thumbnails and Wikipedia summaries.
5. Deterministic offline tests verify JSON schema, unique ranks/ids, valid coordinates, and
   wing membership.

---

## Wave 2 Progress (Shipped: 170 / 500)

Wave 2 added 110 verified places across all 10 wings:

- **Sensational Interiors**: 30 / 50 (+22: Melk Abbey, St. Peter's Basilica, Mezquita of Cordoba, Sheikh Zayed Mosque, San Rocco Venice, KHM Cupola Hall, St. Mark's Mosaics, Pantheon Rome, Grand Central, Palau de la Musica, Palais Garnier, Blue Mosque, King's College Chapel, Salt Cathedral of Zipaquira, Shah Mosque Isfahan, Registan Tilya-Kori, etc.)
- **Active Volcanoes & Calderas**: 30 / 50 (+22: Fagradalsfjall, Erta Ale Lava Lake, Nyiragongo, Crater Lake, Teide, Piton de la Fournaise, Sakurajima, Mount Yasur, Cotopaxi, Villarrica, Kawah Ijen, Mount St. Helens, Yellowstone Grand Prismatic, Ngorongoro Crater, Sete Cidades, Volcan de Fuego, Pinatubo, Tongariro Emerald Lakes, etc.)
- **High Peaks & Alpine**: 28 / 50 (+22: Jungfraujoch, Dachstein Skywalk, Fitz Roy, Kirkjufell, Trolltunga, Preikestolen, Zugspitze, Seceda, Alpe di Siusi, Moraine Lake, Mount Cook, Denali, Annapurna Base Camp, Laguna 69, Milford Sound, Schilthorn, Kitzsteinhorn, Stelvio Pass, Krimml Falls, Kilimanjaro, Table Mountain, Quiraing)
- **Lost Cities & Wonders**: 15 / 50 (+8: Chichen Itza, Teotihuacan, Tikal, Bagan, Persepolis, Pompeii, Stonehenge, Easter Island)
- **Palaces & Strongholds**: 13 / 50 (+8: Forbidden City, Hohensalzburg, Edinburgh Castle, Pena Palace, Generalife, Chambord, Alcazar of Seville, Matsumoto Castle)
- **Canyons & Extreme Earth**: 14 / 50 (+8: Antelope Canyon, Pamukkale, Ha Long Bay, Giant's Causeway, Verdon Gorge, Fish River Canyon, Lencois Maranhenses, Skocjan Caves)
- **Iconic Streets & Cities**: 11 / 50 (+6: Prague Old Town, Nyhavn, Chefchaouen, Jemaa el-Fnaa, Times Square, Alfama Lisbon)
- **Temples & Sanctuaries**: 10 / 50 (+5: Golden Temple, Sumela Monastery, Senso-ji, Shwedagon, Abu Simbel)
- **Libraries & Architecture**: 10 / 50 (+5: Trinity Long Room, Elbphilharmonie, Guggenheim Bilbao, Vienna State Opera, Bibliotheca Alexandrina)
- **Edge of the World**: 9 / 50 (+4: Erg Chebbi Sahara, Tromso Fjellheisen, Svalbard, Paradise Bay Antarctica)

---

## Wave 3 Progress (Shipped: 300 / 500)

Wave 3 added 130 verified places across all 10 wings, prioritizing Lost Cities, Palaces, Extreme Earth, and Sanctuaries across Asia, Africa, South America, Europe, and Oceania:

- **Lost Cities & Wonders**: 35 / 50 (+20: Mesa Verde, Palenque, Uxmal, Chan Chan, Ollantaytambo, Sacsayhuaman, Caral-Supe, Jerash, Baalbek, Ephesus, Pergamon, Delphi, Mycenae, Knossos, Herculaneum, Leptis Magna, Volubilis, Great Zimbabwe, Axum, Sigiriya)
- **Palaces & Strongholds**: 33 / 50 (+20: Windsor Castle, Tower of London, Hampton Court, Chenonceau, Fontainebleau, Carcassonne, Burg Eltz, Wartburg, Heidelberg, Prague Castle, Buda Castle, Wawel, Bran, Corvin, Kronborg, Moscow Kremlin, Hermitage, Amber Fort, Mehrangarh, Osaka Castle)
- **Canyons & Extreme Earth**: 34 / 50 (+20: Bryce Canyon, Zion Angels Landing, Monument Valley, Horseshoe Bend, Yosemite Tunnel View, Niagara Falls, Angel Falls, Kaieteur Falls, Colca Canyon, Blyde River Canyon, Wadi Mujib, Socotra, Jeita Grotto, Waitomo, Twelve Apostles, Uluru, Wave Rock, Zhangye Danxia, Jiuzhaigou, Geirangerfjord)
- **Temples & Sanctuaries**: 30 / 50 (+20: Kinkaku-ji, Todai-ji, Itsukushima, Nikko Toshogu, Koyasan Okunoin, Wat Arun, Wat Rong Khun, Prambanan, Tanah Lot, Ulun Danu, Swayambhunath, Boudhanath, Ellora Kailasa, Ajanta Caves, Meenakshi, Khajuraho, Rila, Ostrog, Montserrat, Rock of Cashel)
- **Iconic Streets & Cities**: 27 / 50 (+16: French Quarter New Orleans, Lombard Street, Omoide Yokocho, Dotonbori, Gamcheon, Bukchon, Hoi An, George Town Penang, Cartagena, Caminito, Valparaiso, Old Havana, Dubrovnik Stradun, Kotor, Bruges, Colmar)
- **Libraries & Architecture**: 24 / 50 (+14: Strahov Library, Wiblingen Library, Joanina Library, Vasconcelos, Tianjin Binhai, Oodi Helsinki, Seattle Central Library, Heydar Aliyev Center, Burj Khalifa, Marina Bay Sands, Petronas Towers, Lotus Temple, La Scala, Walt Disney Concert Hall)
- **Edge of the World**: 23 / 50 (+14: Cape Horn, Ushuaia, South Georgia, Ilulissat, Scoresby Sund, Lofoten Reine, Nordkapp, Gasadalur, Lake Baikal, Gobi Flaming Cliffs, Empty Quarter, White Desert, Dallol, Skeleton Coast)
- **Sensational Interiors**: 32 / 50 (+2: Abbey Library of Saint Gall, Borgund Stave Church)
- **Active Volcanoes & Calderas**: 32 / 50 (+2: Mount Erebus Antarctica, Mount Meru Crater)
- **High Peaks & Alpine**: 30 / 50 (+2: Ben Nevis, Nevado Alpamayo)

---

## Waves 4 & 5 Completion (Shipped: 500 / 500 - All 10 Wings at 50 / 50)

Waves 4 and 5 completed the remaining 200 places so every single one of the 10 thematic wings stands at an exact **50 / 50** (500 total), with verified WGS84 coordinates, tailored camera heading/pitch/FOV, Wikipedia titles, and >= 60-character curatorial annotations enforced in `cargo test`:

- **Sensational Interiors**: `50 / 50` (completed in Wave 4 with St. Vitus, Cologne Cathedral, Florence Dome, Scrovegni Chapel, Palatine Chapel, Monreale, San Vitale, York Minster, Wells Cathedral, Chartres, Mont-Saint-Michel Cloister, Upper Belvedere, Karlskirche, St. Florian, Amber Room, CST Mumbai, Dolmabahce, Qasr Al Watan)
- **Active Volcanoes & Calderas**: `50 / 50` (completed in Wave 4 with Mauna Loa, Haleakala, Lassen Peak, Askja, Krafla, Landmannalaugar, Unzen, Kirishima, Rinjani, Kelimutu, Taal, Mayon, Masaya, Poas, Quilotoa, Osorno, Vulcano, Timanfaya)
- **High Peaks & Alpine**: `50 / 50` (completed in Wave 4 with Eiger North Face, Lauterbrunnen, Pilatus, Grossvenediger, Wildspitze, Nordkette, Lago di Braies, Passo Giau, Pic du Midi, Picos de Europa, Triglav, Rysy, Kazbek, K2 Concordia, Ama Dablam, Yushan, Kinabalu, Half Dome, Grand Teton, Aconcagua)
- **Lost Cities & Wonders**: `50 / 50` (completed in Wave 4 with Karnak, Valley of the Kings, Philae, Meroe, Carthage, El Jem, Paestum, Agrigento, Olympia, Epidaurus, Gobekli Tepe, Cappadocia Goreme, Sukhothai, Terracotta Army, Great Wall Mutianyu)
- **Palaces & Strongholds**: `50 / 50` (completed in Wave 4 with Alhambra San Nicolas, Alcazar of Segovia, Stirling, Eilean Donan, Chillon, Hochosterwitz, Riegersburg, Predjama, Malbork, Trakai, Frederiksborg, Drottningholm, Castel del Monte, Mysore, Udaipur, Gyeongbokgung, Nijo Castle)
- **Canyons & Extreme Earth**: `50 / 50` (completed across Waves 4-5 with Delicate Arch, Badlands, Carlsbad Caverns, Hang Son Doong, Cenote Ik Kil, Marble Caves, Cano Cristales, Great Blue Hole, Fingal's Cave, Cliffs of Moher, Bastei Bridge, Dettifoss, Great Barrier Reef, Tsingy de Bemaraha, Virginia Falls Nahanni, Ban Gioc)
- **Iconic Streets & Cities**: `50 / 50` (completed in Wave 5 with Amsterdam Canals, Charles Bridge, Trastevere, Ponte Vecchio, Positano, Manarola, Montmartre, Barri Gotic, Ronda Puente Nuevo, Rothenburg Plonlein, Spittelberg Vienna, Gamla Stan, Tallinn, Victoria Street Edinburgh, The Shambles, Neal's Yard, DUMBO Brooklyn, Old Quebec, Guanajuato, Cusco Twelve-Angled Stone, Fez Tannery, Jiufen, Bo-Kaap)
- **Temples & Sanctuaries**: `50 / 50` (completed in Wave 5 with Ise Grand Shrine, Ryoan-ji, Byodo-in, Haedong Yonggungsa, Bulguksa, Hanging Monastery, Leshan Giant Buddha, Temple of Heaven, Wat Pho, Wat Phra Kaew, Ta Prohm, Bayon, Varanasi Ghats, Brihadisvara, Hassan II Mosque, Great Mosque of Djenne, Dome of the Rock, Holy Sepulchre, Santiago de Compostela, Las Lajas)
- **Libraries & Architecture**: `50 / 50` (completed in Wave 5 with NYPL Rose Room, Library of Congress, Radcliffe Camera, British Museum Great Court, BnF Salle Ovale, Sainte-Genevieve, Stuttgart Library, Kremsmunster, WU Vienna LC, Rijksmuseum Library, El Escorial, Mafra, Marciana, Vatican Library, George Peabody, Starfield Seoul, Kadokawa Bookshelf Theater, Louvre Abu Dhabi, Golden Gate, Millau Viaduct, Oslo Opera, Harpa, Valencia Arts & Sciences, Brasilia Cathedral, Eiffel Tower, Tokyo Skytree)
- **Edge of the World**: `50 / 50` (completed in Wave 5 with Lemaire Channel, Deception Island, Volunteer Point Falklands, Tristan da Cunha, St. Helena Jacob's Ladder, Pitcairn, Bora Bora, Galapagos Bartolome, Fernando de Noronha, Palau Rock Islands, Kamchatka Valley of Geysers, Lena Pillars, Pamir Ak-Baital, Darvaza Gas Crater, Bozzhyra, Altai Tavan Bogd, Pangong Tso, Spiti Key Monastery, Tassili n'Ajjer, Ennedi Aloba Arch, Richat Structure, Okavango Delta, Mount Thor, Churchill, Utqiagvik, St. Kilda, Cape Reinga)
