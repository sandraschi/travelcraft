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
