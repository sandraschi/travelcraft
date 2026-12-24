use clap::{Parser, Subcommand};
use travelcraft_core::publish::{escape_html, HttpHub};
use travelcraft_core::TravelCraftEngine;

#[derive(Parser)]
#[command(
    name = "travelcraft-cli",
    about = "TravelCraft Local-First Field Guide & Chrono-Cartography CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List available country editions
    Countries,
    /// Inspect country edition details (e.g. JP, AT)
    Inspect { country: String },
    /// Plan chrono-optimized route
    Plan { country: String },
    /// Day-plan for a stay length (1/2/3/5/7/14 days)
    Itinerary {
        country: String,
        #[arg(default_value_t = 3)]
        days: u32,
    },
    /// Identify a sight from GPS + hint (offline: Stephansdom, KHM Caravaggio, Klimt Kiss)
    Identify {
        #[arg(default_value_t = 48.2085)]
        lat: f64,
        #[arg(default_value_t = 16.3738)]
        lon: f64,
        #[arg(default_value = "")]
        hint: String,
    },
    /// SightLens capture: identify + log photo with GPS source
    Capture {
        photo: String,
        #[arg(default_value = "manual")]
        gps_source: String,
        #[arg(default_value_t = 48.2085)]
        lat: f64,
        #[arg(default_value_t = 16.3738)]
        lon: f64,
        #[arg(default_value = "")]
        hint: String,
    },
    /// Real places nearby from OpenStreetMap (online; cached 24 h, falls back to the cache)
    Nearby {
        /// Curated category, e.g. bicycle_repair, pharmacy, toilets, cafe
        category: Option<String>,
        #[arg(long)]
        key: Option<String>,
        #[arg(long)]
        value: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        lat: Option<f64>,
        #[arg(long, allow_hyphen_values = true)]
        lon: Option<f64>,
        /// Major AT or JP city name, e.g. Wien, Graz, Tokyo, Kyoto
        #[arg(long)]
        place: Option<String>,
        #[arg(long)]
        radius: Option<u32>,
        #[arg(long)]
        limit: Option<usize>,
        /// Skip a fresh cache entry and query live
        #[arg(long)]
        refresh: bool,
    },
    /// List the durable travel journal, newest first
    Journal {
        #[arg(default_value_t = 20)]
        limit: usize,
    },
    /// Chat about a sight (offline blob-grounded; online LLM via Ollama when reachable)
    Chat {
        #[arg(long, default_value = "caravaggio")]
        about: String,
        question: String,
        #[arg(default_value_t = 48.2039)]
        lat: f64,
        #[arg(default_value_t = 16.3619)]
        lon: f64,
    },
    /// Local fleet transit. status, stops, departures, live, or disruptions.
    /// gtfs-mcp serves schedules. publictransport-mcp serves Vienna live data.
    Transit {
        #[arg(default_value = "status")]
        operation: String,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        stop_id: Option<String>,
        #[arg(long)]
        rbl: Option<String>,
        #[arg(long)]
        feed_id: Option<String>,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long)]
        sight: Option<String>,
    },
    /// Serve a mobile-friendly dossier site for iPad (pair with `tailscale funnel <port>`)
    Serve {
        #[arg(default_value_t = 14130)]
        port: u16,
    },
    /// Publish a sight dossier to the fleet Intel Hub (iPad reads it at :11027)
    Publish {
        /// Hint, place id or part of the name, e.g. stephansdom
        #[arg(long)]
        about: String,
        #[arg(long, default_value = "http://127.0.0.1:11027")]
        hub_url: String,
    },
    /// Country & City Cartridges: list, seed-all, show, tile-plan
    Cartridge {
        /// list | seed-all | show | tile-plan
        action: String,
        /// Cartridge id (e.g. it-venice, jp-kyoto, gb-london, fr-paris, at-salzburg)
        id: Option<String>,
        #[arg(long, default_value_t = 12)]
        min_zoom: u8,
        #[arg(long, default_value_t = 15)]
        max_zoom: u8,
    },
    /// Universal Notebook Trips: list, create, export
    Trip {
        /// list | create | export
        action: String,
        /// Trip id or title
        value: Option<String>,
    },
    /// Universal Notebook entries: add, query
    Notebook {
        /// add | query
        action: String,
        #[arg(long)]
        trip_id: Option<String>,
        #[arg(long)]
        cartridge_id: Option<String>,
        #[arg(long)]
        country: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        body: Option<String>,
        #[arg(long)]
        search: Option<String>,
    },
    /// LensCraft real-photo identification via local Ollama vision
    Lens {
        /// status | identify
        action: String,
        photo_path: Option<String>,
        #[arg(long)]
        cartridge_id: Option<String>,
        #[arg(long)]
        place: Option<String>,
        #[arg(long)]
        log_trip_id: Option<String>,
    },
    /// Offline cartridge phrasebook & companion Ollama translation
    Translate {
        /// phrases | text
        action: String,
        /// Cartridge id (for phrases) or text to translate (for text)
        input: String,
        #[arg(long, default_value = "Italian")]
        to: String,
        #[arg(long)]
        cartridge_id: Option<String>,
    },
    /// Virtual Travel ('Wander'): list, jump, random, star, rate
    Wander {
        /// list | jump | random | star | rate
        action: String,
        /// Query (for jump) or place id (for star/rate)
        value: Option<String>,
        #[arg(long, default_value = "all")]
        filter: String,
        #[arg(long, default_value = "rating")]
        sort: String,
        #[arg(long)]
        rating: Option<u8>,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let engine = TravelCraftEngine::open_default()?;

    match cli.command {
        Commands::Countries => {
            let editions = engine.list_countries();
            println!("{}", serde_json::to_string_pretty(&editions)?);
        }
        Commands::Inspect { country } => {
            let edition = engine.get_country(&country)?;
            println!("{}", serde_json::to_string_pretty(&edition)?);
        }
        Commands::Plan { country } => {
            let plan = engine.plan_optimized_route(&country)?;
            println!("{}", serde_json::to_string_pretty(&plan)?);
        }
        Commands::Itinerary { country, days } => {
            let itin = engine.plan_itinerary(&country, days)?;
            println!("{}", serde_json::to_string_pretty(&itin)?);
        }
        Commands::Identify { lat, lon, hint } => match engine.identify_sight(lat, lon, &hint) {
            Ok(hit) => println!("{}", serde_json::to_string_pretty(&hit)?),
            Err(e) => eprintln!("no match: {e}"),
        },
        Commands::Capture {
            photo,
            gps_source,
            lat,
            lon,
            hint,
        } => {
            let res = engine.sightlens_capture(&photo, Some(lat), Some(lon), &gps_source, &hint)?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        Commands::Nearby {
            category,
            key,
            value,
            lat,
            lon,
            place,
            radius,
            limit,
            refresh,
        } => {
            let req = travelcraft_core::nearby::NearbyRequest {
                category,
                key,
                value,
                lat,
                lon,
                place,
                radius_m: radius,
                limit,
                refresh,
            };
            println!("{}", serde_json::to_string_pretty(&engine.nearby(&req)?)?);
        }
        Commands::Journal { limit } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&engine.list_journal(limit)?)?
            );
        }
        Commands::Chat {
            about,
            question,
            lat,
            lon,
        } => {
            let sight = if about.trim().is_empty() {
                engine.identify_sight(lat, lon, "")?
            } else {
                engine.find_sight(&about)?
            };
            let ctx = engine.sight_chat_context(&sight);
            let out = serde_json::json!({
                "sight": sight.name,
                "system_prompt": ctx.system_prompt(),
                "offline_answer": engine.sight_chat_offline(&sight, &question),
                "map_blob": ctx.map_blob,
                "transit_blob": ctx.transit_blob,
                "note": "Online answer: run the GUI Sight Chat tab (Ollama :11434) or POST system_prompt+question to your LLM.",
            });
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        Commands::Transit {
            operation,
            query,
            stop_id,
            rbl,
            feed_id,
            limit,
            sight,
        } => {
            let req = travelcraft_core::fleet::TransitRequest {
                operation,
                query,
                stop_id,
                rbl,
                feed_id,
                limit,
                sight_id: sight,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&travelcraft_core::fleet::transit(&engine, &req)?)?
            );
        }
        Commands::Serve { port } => {
            run_mobile_server(&engine, port)?;
        }
        Commands::Publish { about, hub_url } => {
            let sight = engine.find_sight(&about)?;
            let receipt = engine.publish_sight_with(&HttpHub::new()?, &hub_url, &sight)?;
            println!("{}", serde_json::to_string_pretty(&receipt)?);
            if let Some(path) = &receipt.url_path {
                println!("Open {}{path}", receipt.hub_url);
            }
        }
        Commands::Cartridge {
            action,
            id,
            min_zoom,
            max_zoom,
        } => match action.as_str() {
            "list" => {
                let list = engine
                    .cartridge_list(&travelcraft_core::cartridges::CartridgeFilter::default())?;
                println!("{}", serde_json::to_string_pretty(&list)?);
            }
            "seed-all" => {
                let list = engine.cartridge_seed_all()?;
                println!("{}", serde_json::to_string_pretty(&list)?);
            }
            "show" => {
                let cid = id.ok_or("missing cartridge id")?;
                let resolved = engine.cartridge_resolve(&cid)?;
                println!("{}", serde_json::to_string_pretty(&resolved)?);
            }
            "tile-plan" => {
                let cid = id.ok_or("missing cartridge id")?;
                let plan = engine.cartridge_tile_plan(&cid, min_zoom, max_zoom)?;
                println!("{}", serde_json::to_string_pretty(&plan)?);
            }
            other => {
                eprintln!(
                    "unknown cartridge action '{other}'; expected list|seed-all|show|tile-plan"
                );
                std::process::exit(1);
            }
        },
        Commands::Trip { action, value } => match action.as_str() {
            "list" => println!("{}", serde_json::to_string_pretty(&engine.trip_list()?)?),
            "create" => {
                let title = value.ok_or("missing trip title")?;
                let trip = engine.trip_create(&travelcraft_core::notebook::NewTrip {
                    trip_id: None,
                    title,
                    start_date: None,
                    end_date: None,
                    cartridge_ids: Vec::new(),
                    status: travelcraft_core::notebook::TripStatus::Active,
                    notes: String::new(),
                })?;
                println!("{}", serde_json::to_string_pretty(&trip)?);
            }
            "export" => {
                let tid = value.ok_or("missing trip_id")?;
                println!("{}", engine.trip_export_markdown(&tid)?);
            }
            other => {
                eprintln!("unknown trip action '{other}'; expected list|create|export");
                std::process::exit(1);
            }
        },
        Commands::Notebook {
            action,
            trip_id,
            cartridge_id,
            country,
            title,
            body,
            search,
        } => match action.as_str() {
            "add" => {
                let req = travelcraft_core::notebook::NewNotebookEntry {
                    trip_id,
                    cartridge_id,
                    country_code: country,
                    waypoint_id: None,
                    kind: travelcraft_core::notebook::NotebookKind::Reflection,
                    day_index: None,
                    title: title.unwrap_or_default(),
                    body: body.ok_or("missing --body")?,
                    sensory_notes: String::new(),
                    photo_uris: Vec::new(),
                    lat: None,
                    lon: None,
                    tags: Vec::new(),
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&engine.notebook_add(&req)?)?
                );
            }
            "query" => {
                let q = travelcraft_core::notebook::NotebookQuery {
                    trip_id,
                    cartridge_id,
                    country_code: country,
                    search,
                    ..travelcraft_core::notebook::NotebookQuery::default()
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&engine.notebook_query(&q)?)?
                );
            }
            other => {
                eprintln!("unknown notebook action '{other}'; expected add|query");
                std::process::exit(1);
            }
        },
        Commands::Lens {
            action,
            photo_path,
            cartridge_id,
            place,
            log_trip_id,
        } => match action.as_str() {
            "status" => println!(
                "{}",
                serde_json::to_string_pretty(&engine.lens_status(None)?)?
            ),
            "identify" => {
                let req = travelcraft_core::lens::LensIdentifyRequest {
                    photo_path: photo_path.ok_or("missing photo_path")?,
                    cartridge_id,
                    place,
                    log_trip_id,
                    ..travelcraft_core::lens::LensIdentifyRequest::default()
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&engine.lens_identify(&req)?)?
                );
            }
            other => {
                eprintln!("unknown lens action '{other}'; expected status|identify");
                std::process::exit(1);
            }
        },
        Commands::Translate {
            action,
            input,
            to,
            cartridge_id,
        } => match action.as_str() {
            "phrases" => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&engine.translate_phrases(&input, None)?)?
                );
            }
            "text" => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&engine.translate_text(
                        &input,
                        &to,
                        cartridge_id.as_deref(),
                        None
                    )?)?
                );
            }
            other => {
                eprintln!("unknown translate action '{other}'; expected phrases|text");
                std::process::exit(1);
            }
        },
        Commands::Wander {
            action,
            value,
            filter,
            sort,
            rating,
        } => {
            use travelcraft_core::wander::{LiveWanderTransport, WanderFilter, WanderSort};
            match action.as_str() {
                "list" => {
                    let places = engine
                        .wander_list(WanderFilter::parse(&filter), WanderSort::parse(&sort))?;
                    println!("{}", serde_json::to_string_pretty(&places)?);
                }
                "random" => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&engine.wander_random(None)?)?
                    );
                }
                "jump" => {
                    let Some(q) = value else {
                        eprintln!("jump requires a query or preset name");
                        std::process::exit(1);
                    };
                    let transport = LiveWanderTransport::new()?;
                    let place = engine.wander_jump_query_with(&q, &transport)?;
                    println!("{}", serde_json::to_string_pretty(&place)?);
                }
                "star" => {
                    let Some(id) = value else {
                        eprintln!("star requires a place id");
                        std::process::exit(1);
                    };
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&engine.wander_star(&id, true)?)?
                    );
                }
                "rate" => {
                    let (Some(id), Some(r)) = (value, rating) else {
                        eprintln!("rate requires a place id and --rating 0..5");
                        std::process::exit(1);
                    };
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&engine.wander_rate(&id, r)?)?
                    );
                }
                other => {
                    eprintln!(
                        "unknown wander action '{other}'; expected list|jump|random|star|rate"
                    );
                    std::process::exit(1);
                }
            }
        }
    }
    Ok(())
}

fn mobile_index(engine: &TravelCraftEngine) -> String {
    let mut cards = String::new();
    for cc in ["AT", "JP"] {
        if let Ok(ed) = engine.get_country(cc) {
            cards.push_str(&format!(
                "<div class=\"card\"><h2>{}</h2><p>{}</p><ul>",
                escape_html(&ed.title),
                escape_html(&ed.subtitle)
            ));
            for route in &ed.curated_routes {
                for w in &route.waypoints {
                    cards.push_str(&format!(
                        "<li><a href=\"/sight/{}\">{}</a> <span class=\"meta\">{} AD</span></li>",
                        escape_html(&w.id),
                        escape_html(&w.name),
                        w.year_ad
                    ));
                }
            }
            cards.push_str("</ul></div>");
        }
    }
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
        <title>TravelCraft field guide</title>\
        <style>body{{background:#050810;color:#fff;font-family:system-ui,sans-serif;margin:0;padding:20px;font-size:19px;line-height:1.6}}h1{{font-size:32px;color:#ffcd69}}h2{{font-size:24px;color:#82f5d2}}.card{{background:#0e1422;border:2px solid #5a82b9;border-radius:10px;padding:16px;margin:14px 0}}.meta{{color:#d0e4fc;font-size:16px}}a{{color:#ffcd69;font-size:20px}}</style>\
        </head><body><h1>TravelCraft field guide</h1>\
        <p>Offline dossiers for iPad. Start: <a href=\"/sight/at_stephansdom\">Stephansdom</a> - \
        <a href=\"/sight/khm_caravaggio_rosenkranz\">Caravaggio (KHM)</a></p>{cards}\
        <p class=\"meta\">Desktop app: SightLens + Sight Chat. This page: <a href=\"/health\">/health</a></p>\
        </body></html>"
    )
}

/// Minimal mobile HTTP server (std + tokio, no extra deps).
/// iPad path: run this, then `tailscale funnel <port>` (public) or
/// `tailscale serve` (tailnet-only), open the URL on iPad Safari.
fn run_mobile_server(
    _engine: &TravelCraftEngine,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        println!("[travelcraft] mobile server on http://127.0.0.1:{port}/");
        println!("[travelcraft] iPad via tailnet: http://<goliath-tailnet-name>:{port}/");
        println!("[travelcraft] iPad via funnel (public): tailscale funnel {port}");
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                continue;
            };
            // Rebuild per request (in-memory engine is cheap).
            let eng = match TravelCraftEngine::new_in_memory() {
                Ok(e) => e,
                Err(_) => continue,
            };
            tokio::spawn(async move {
                use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
                let mut lines = tokio::io::BufReader::new(&mut sock).lines();
                let req = lines.next_line().await.ok().flatten().unwrap_or_default();
                let path = req
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .split('?')
                    .next()
                    .unwrap_or("/")
                    .to_string();
                // Drain headers.
                while let Ok(Some(l)) = lines.next_line().await {
                    if l.trim().is_empty() {
                        break;
                    }
                }
                let (status, body) = if path == "/" {
                    ("200 OK", mobile_index(&eng))
                } else if path == "/health" {
                    ("200 OK", "{\"status\":\"ready\",\"app\":\"travelcraft-mobile\"}".to_string())
                } else if let Some(id) = path.strip_prefix("/sight/") {
                    let id = id.trim().trim_end_matches('/');
                    match eng.find_sight(id).ok() {
                        Some(h) => ("200 OK", eng.sight_page_html(&h)),
                        None => ("404 NOT FOUND", "<h1>Unknown sight</h1><p><a href=\"/\">Back</a></p>".to_string()),
                    }
                } else {
                    ("404 NOT FOUND", "<h1>Not found</h1><p><a href=\"/\">Back</a></p>".to_string())
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(body.as_bytes()).await;
            });
        }
        #[allow(unreachable_code)]
        Ok::<(), Box<dyn std::error::Error>>(())
    })
}
