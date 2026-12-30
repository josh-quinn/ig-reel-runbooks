use crate::activity::Asked;
use crate::ai::{Job, PRESETS, Run, Worker};
use crate::changing::Pick;
use crate::db::{Db, Filter, Section};
use crate::making::Unmade;
use crate::playing::{self, Part, Player, Wanted};
use crate::runbooks::FULLER;
use crate::tidy::Choices;
use crate::{Result, config::Config};
use serde::Deserialize;
use serde_json::json;
use std::io::Write;

const PAGE: &str = include_str!("../web/index.html");
const SCRIPT: &str = include_str!("../web/app.js");
const RUNBOOKS: &str = include_str!("../web/runbooks.js");
const MAKING: &str = include_str!("../web/making.js");
const UPDATING: &str = include_str!("../web/updating.js");
const PLAYER: &str = include_str!("../web/player.js");
const TIDY: &str = include_str!("../web/tidy.js");
const ASKING: &str = include_str!("../web/asking.js");
const ACTIVITY: &str = include_str!("../web/activity.js");
const STYLE: &str = include_str!("../web/app.css");
const ICONS: &str = include_str!("../web/icons.js");
const FAVICON: &[u8] = include_bytes!("../web/favicon.png");
const APP_ICON: &[u8] = include_bytes!("../web/icon.png");
const INTER: &[u8] = include_bytes!("../web/fonts/Inter.ttf");
const SPACE_GROTESK: &[u8] = include_bytes!("../web/fonts/SpaceGrotesk.ttf");

#[derive(Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub host: &'a str,
    pub origin: Option<&'a str>,
    pub body: &'a str,
}

pub struct Response {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum GroupAction {
    Create {
        name: String,
        parent: Option<i64>,
        #[serde(default)]
        section: Section,
    },
    Rename {
        id: i64,
        name: String,
    },
    /// Without an icon the page picks one from the name.
    Icon {
        id: i64,
        icon: Option<String>,
    },
    /// Without `into` the folder goes to the top level.
    Move {
        id: i64,
        into: Option<i64>,
    },
    /// Right above the folder `before`, or last.
    Order {
        id: i64,
        into: Option<i64>,
        before: Option<i64>,
    },
    Combine {
        id: i64,
        onto: i64,
    },
    Merge {
        id: i64,
        into: i64,
    },
    Delete {
        id: i64,
    },
}

/// Posts that the owner may play next, the most likely first.
#[derive(Deserialize)]
struct Ahead {
    posts: Vec<i64>,
}

#[derive(Deserialize)]
struct Place {
    posts: Vec<i64>,
    #[serde(default)]
    add: Vec<i64>,
    #[serde(default)]
    remove: Vec<i64>,
    #[serde(default)]
    only: bool,
}

#[derive(Deserialize)]
struct Ask {
    posts: Vec<i64>,
    /// A preset name, or empty for the owner's own text.
    #[serde(default)]
    preset: String,
    #[serde(default)]
    text: String,
}

/// What to do of a change that an answer proposed.
#[derive(Deserialize)]
struct Apply {
    question: i64,
    picks: Vec<Pick>,
}

#[derive(Deserialize)]
struct Question {
    question: String,
    /// The conversation it continues.
    conversation: Option<i64>,
}

#[derive(Deserialize)]
struct Make {
    posts: Vec<i64>,
}

#[derive(Deserialize)]
struct Update {
    full: bool,
}

#[derive(Deserialize)]
struct Organise {
    posts: Vec<i64>,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Review {
    Apply {
        ids: Vec<i64>,
    },
    Dismiss {
        ids: Vec<i64>,
    },
    /// Brings back dismissed suggestions.
    Restore {
        suggestions: Vec<Suggestion>,
    },
}

#[derive(Deserialize)]
struct Suggestion {
    post: i64,
    from: Option<i64>,
    into: String,
}

#[derive(Deserialize)]
struct Tidy {
    #[serde(default)]
    section: Section,
    #[serde(flatten)]
    action: TidyAction,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum TidyAction {
    /// With `within` the plan is about what is in that folder.
    Start {
        note: String,
        #[serde(default)]
        within: Option<i64>,
    },
    Continue,
    Choose {
        choices: Choices,
    },
    Discard,
    Restore,
    Apply,
}

pub fn serve(config: Config) -> Result<()> {
    let port = config.port;
    let mut db = Db::open(&config.database, &config.data_dir)?;
    if let Some(days) = config.activity_days {
        db.forget_activity(days)?;
    }
    let worker = Worker::start(config)?;
    let server = tiny_http::Server::http(("127.0.0.1", port))?;
    println!("Open http://127.0.0.1:{port}  (Ctrl-C stops)");
    answer_all(&server, &mut db, &worker, port)
}

/// The longest body read. An export of many thousand posts is tens of megabytes.
fn most_bytes(url: &str) -> u64 {
    if url == "/api/import" {
        100_000_000
    } else {
        1_000_000
    }
}

fn answer_all(server: &tiny_http::Server, db: &mut Db, worker: &Worker, port: u16) -> Result<()> {
    for mut request in server.incoming_requests() {
        let header = |name: &'static str| {
            request
                .headers()
                .iter()
                .find(|h| h.field.equiv(name))
                .map(|h| h.value.as_str().to_string())
        };
        let (host, origin) = (header("Host").unwrap_or_default(), header("Origin"));
        let (site, range) = (header("Sec-Fetch-Site"), header("Range"));
        let mut body = String::new();
        let most = most_bytes(request.url());
        let limited = std::io::Read::take(request.as_reader(), most);
        if std::io::Read::read_to_string(&mut { limited }, &mut body).is_err() {
            continue;
        }
        let asked = Request {
            method: request.method().as_str(),
            url: request.url(),
            host: &host,
            origin: origin.as_deref(),
            body: &body,
        };
        // These wait for Instagram, which must not keep the page waiting. Another website could ask for them as a picture.
        if allowed(&asked, port)
            && site.is_none_or(|site| site == "same-origin")
            && let Some(media) = media(db, &asked, range.as_deref())
        {
            let player = worker.player.clone();
            let mut out = request.into_writer();
            std::thread::spawn(move || media.answer(&player, &mut out));
            continue;
        }
        let response = handle(db, worker, port, &asked);
        let mut out = request.into_writer();
        write_reply(&mut out, &response);
    }
    Ok(())
}

fn write_reply(out: &mut dyn Write, response: &Response) {
    // Pictures and fonts rarely change; the page itself must follow a new version of the app.
    let cache = match response.kind {
        "image/jpeg" | "font/ttf" => "private, max-age=86400",
        _ => "no-cache",
    };
    // Written by hand because tiny_http cannot close a connection, and a few open ones block the next.
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {cache}\r\n\
         Content-Security-Policy: default-src 'self'; frame-src https://www.instagram.com; frame-ancestors 'none'\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        response.status,
        tiny_http::StatusCode(response.status).default_reason_phrase(),
        response.kind,
        response.body.len(),
    );
    // A browser that goes away mid-reply must not stop the server.
    let _ = out
        .write_all(head.as_bytes())
        .and_then(|()| out.write_all(&response.body))
        .and_then(|()| out.flush());
}

/// What the page asks of Instagram through the app: which pictures and videos a post has, or one of them.
enum Media {
    List(playing::Post),
    File(Wanted),
}

impl Media {
    fn answer(self, player: &Player, out: &mut dyn Write) {
        match self {
            Media::File(wanted) => player.send(&wanted, out),
            Media::List(post) => {
                let (status, body) = match player.slides(&post) {
                    Ok(slides) => (200, json!({"slides": slides})),
                    Err(error) => (400, json!({"error": error.to_string()})),
                };
                write_reply(out, &reply(status, "application/json", body.to_string()));
            }
        }
    }
}

fn on_instagram(post: crate::db::Post) -> playing::Post {
    playing::Post {
        shortcode: post.shortcode,
        url: post.url,
    }
}

/// `/api/media/<post>` is the list, `/media/<post>/<slide>/film` and `/picture` are the files.
fn media(db: &Db, request: &Request, range: Option<&str>) -> Option<Media> {
    if request.method != "GET" {
        return None;
    }
    if let Some(id) = request.url.strip_prefix("/api/media/") {
        let post = db.post(id.parse().ok()?).ok()?;
        return Some(Media::List(on_instagram(post)));
    }
    let mut parts = request.url.strip_prefix("/media/")?.split('/');
    let post = db.post(parts.next()?.parse().ok()?).ok()?;
    let slide = parts.next()?.parse().ok()?;
    let part = match parts.next()? {
        "film" => Part::Film,
        "picture" => Part::Picture,
        _ => return None,
    };
    Some(Media::File(Wanted {
        post: on_instagram(post),
        slide,
        part,
        range: range.and_then(playing::range),
    }))
}

/// Only this machine's own page may talk to the app.
fn allowed(request: &Request, port: u16) -> bool {
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let own = |origin: &str| hosts.iter().any(|h| origin == format!("http://{h}"));
    hosts.iter().any(|h| h == request.host)
        && match request.origin {
            Some(origin) => own(origin),
            None => request.method == "GET",
        }
}

fn reply(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Response {
    Response {
        status,
        kind,
        body: body.into(),
    }
}

pub fn handle(db: &mut Db, worker: &Worker, port: u16, request: &Request) -> Response {
    if !allowed(request, port) {
        return reply(403, "text/plain", "refused");
    }
    match route(db, worker, request) {
        Ok(response) => response,
        Err(error) => reply(
            400,
            "application/json",
            json!({"error": error.to_string()}).to_string(),
        ),
    }
}

fn route(db: &mut Db, worker: &Worker, request: &Request) -> Result<Response> {
    let (path, query) = request.url.split_once('?').unwrap_or((request.url, ""));
    let value = |key: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| decode(v))
            .unwrap_or_default()
    };
    let group = || -> Result<Option<Option<i64>>> {
        Ok(match value("group").as_str() {
            "" => None,
            "unsorted" => Some(None),
            id => Some(Some(id.parse()?)),
        })
    };
    let ok = |value: serde_json::Value| Ok(reply(200, "application/json", value.to_string()));
    match (request.method, path) {
        ("GET", "/") => Ok(reply(200, "text/html; charset=utf-8", PAGE)),
        ("GET", "/app.js") => Ok(reply(200, "text/javascript; charset=utf-8", SCRIPT)),
        ("GET", "/runbooks.js") => Ok(reply(200, "text/javascript; charset=utf-8", RUNBOOKS)),
        ("GET", "/making.js") => Ok(reply(200, "text/javascript; charset=utf-8", MAKING)),
        ("GET", "/updating.js") => Ok(reply(200, "text/javascript; charset=utf-8", UPDATING)),
        ("GET", "/player.js") => Ok(reply(200, "text/javascript; charset=utf-8", PLAYER)),
        ("GET", "/tidy.js") => Ok(reply(200, "text/javascript; charset=utf-8", TIDY)),
        ("GET", "/asking.js") => Ok(reply(200, "text/javascript; charset=utf-8", ASKING)),
        ("GET", "/activity.js") => Ok(reply(200, "text/javascript; charset=utf-8", ACTIVITY)),
        ("GET", "/app.css") => Ok(reply(200, "text/css; charset=utf-8", STYLE)),
        ("GET", "/icons.js") => Ok(reply(200, "text/javascript; charset=utf-8", ICONS)),
        ("GET", "/favicon.png") => Ok(reply(200, "image/png", FAVICON)),
        ("GET", "/icon.png") => Ok(reply(200, "image/png", APP_ICON)),
        ("GET", "/fonts/Inter.ttf") => Ok(reply(200, "font/ttf", INTER)),
        ("GET", "/fonts/SpaceGrotesk.ttf") => Ok(reply(200, "font/ttf", SPACE_GROTESK)),
        ("GET", "/api/posts") => {
            let posts = db.posts(&Filter {
                text: &value("q"),
                group: group()?,
                kind: &value("type"),
                ..Filter::default()
            })?;
            ok(serde_json::to_value(posts)?)
        }
        ("GET", "/api/runbooks") => {
            db.file_runbooks()?;
            ok(serde_json::to_value(db.runbooks(&value("q"), group()?)?)?)
        }
        ("GET", "/api/unmade") => {
            let which: Unmade = serde_json::from_value(value("which").into())?;
            ok(serde_json::to_value(db.unmade(which, &value("q"))?)?)
        }
        ("GET", "/api/groups") if value("section") == "runbooks" => {
            db.file_runbooks()?;
            let (total, unsorted) = db.runbook_totals()?;
            let groups = db.groups(Section::Runbooks)?;
            ok(
                json!({"total": total, "unsorted": unsorted, "groups": groups, "undo": db.undo_label()?, "redo": db.redo_label()?,
                       "unmade": {"waiting": db.unmade_count(Unmade::Waiting)?, "unavailable": db.unmade_count(Unmade::Unavailable)?,
                                  "skipped": db.unmade_count(Unmade::Skipped)?}}),
            )
        }
        ("GET", "/api/groups") => {
            let total: i64 = db
                .conn
                .query_row("SELECT count(*) FROM posts", [], |r| r.get(0))?;
            let unsorted: i64 = db.conn.query_row(
                "SELECT count(*) FROM posts WHERE id NOT IN (
                 SELECT m.post_id FROM membership m JOIN groups g ON g.id = m.group_id WHERE g.section = 'posts')",
                [],
                |r| r.get(0),
            )?;
            ok(
                json!({"total": total, "unsorted": unsorted, "groups": db.groups(Section::Posts)?, "undo": db.undo_label()?, "redo": db.redo_label()?, "new": db.new_posts()?}),
            )
        }
        ("GET", path) if path.starts_with("/api/post/") => {
            let id = path.trim_start_matches("/api/post/").parse()?;
            let mut results = db.results(id)?;
            results.retain(|r| r.label != FULLER);
            let post = db.post(id)?;
            let reel_status = db.reel_status(&post.shortcode)?;
            let activity = db.activity(&Asked {
                post: Some(id),
                ..Asked::default()
            })?;
            ok(
                json!({"activity": activity, "post": post, "comments": db.comments(id)?, "results": results, "reel_status": reel_status,
                       "runbook": db.runbook(id)?.map(|r| r.title)}),
            )
        }
        ("GET", path) if path.starts_with("/api/runbook/") => {
            let id = path.trim_start_matches("/api/runbook/");
            if let Some(id) = id.strip_suffix("/prompt") {
                let shortcode = db.post(id.parse()?)?.shortcode;
                return ok(json!({"prompt": worker.develop_prompt(&shortcode)?}));
            }
            let id = id.parse()?;
            let mut results = db.results(id)?;
            results.retain(|r| r.label == FULLER);
            ok(
                json!({"runbook": db.runbook(id)?, "text": db.runbook_text(id)?, "post": db.post(id)?,
                       "comments": db.comments(id)?, "results": results}),
            )
        }
        // Apart from the post, which is shown at once.
        ("GET", path) if path.starts_with("/api/related/") => {
            let id = path.trim_start_matches("/api/related/").parse()?;
            ok(json!(db.related(id)?))
        }
        ("GET", "/api/activity") => {
            let entries = db.activity(&Asked {
                only: &value("only"),
                post: value("post").parse().ok(),
                before: value("before").parse().ok(),
            })?;
            // The later parts of the list leave the totals as they are.
            let totals = match value("before").as_str() {
                "" => Some(db.activity_totals()?),
                _ => None,
            };
            ok(json!({"entries": entries, "totals": totals}))
        }
        ("GET", "/api/asked") => ok(json!(db.conversations()?)),
        ("GET", path) if path.starts_with("/api/asked/") => {
            ok(db.conversation(path.trim_start_matches("/api/asked/").parse()?)?)
        }
        ("GET", "/api/ai") => {
            let presets: Vec<&str> = PRESETS.iter().map(|(name, _)| *name).collect();
            // Only what the sidebar says about each plan; the review asks for the rest.
            let plan = |section| -> Result<serde_json::Value> {
                let stored = db.tidy_plan(section)?;
                let used = db.plan_usage(section)?;
                Ok(stored.map_or(
                    json!(null),
                    |s| json!({"state": s.state, "reason": s.reason, "within": s.within, "note": s.note, "used": used}),
                ))
            };
            let plans =
                json!({"posts": plan(Section::Posts)?, "runbooks": plan(Section::Runbooks)?});
            ok(
                json!({"status": worker.status(), "asking": worker.asker.status(), "making": worker.maker.status(),
                       "updating": worker.updater.status(), "updated": db.last_updates()?, "update_unavailable": worker.updater.unavailable(), "settings_file": worker.updater.settings_file(), "media_ahead": worker.media_ahead(), "proposals": db.proposals()?, "plans": plans,
                       "presets": presets}),
            )
        }
        ("GET", path) if path.starts_with("/picture/") => {
            let code = path.trim_start_matches("/picture/");
            // Only a known shortcode becomes part of a file path.
            if db.shortcode_exists(code)?
                && let Ok(bytes) = std::fs::read(db.pictures.join(format!("{code}.jpg")))
            {
                return Ok(reply(200, "image/jpeg", bytes));
            }
            Ok(reply(404, "text/plain", "no picture"))
        }
        ("POST", "/api/groups") => {
            match serde_json::from_str(request.body)? {
                GroupAction::Create {
                    name,
                    parent,
                    section,
                } => {
                    return ok(json!({"id": db.create_group(&name, parent, section)?}));
                }
                GroupAction::Combine { id, onto } => {
                    return ok(json!({"id": db.combine_groups(id, onto)?}));
                }
                GroupAction::Icon { id, icon } => db.set_icon(id, icon.as_deref())?,
                GroupAction::Move { id, into } => db.move_group(id, into)?,
                GroupAction::Order { id, into, before } => db.order_group(id, into, before)?,
                GroupAction::Rename { id, name } => db.rename_group(id, &name)?,
                GroupAction::Merge { id, into } => db.merge_groups(id, into)?,
                GroupAction::Delete { id } => db.delete_group(id)?,
            }
            ok(json!({}))
        }
        ("POST", "/api/place") => {
            let place: Place = serde_json::from_str(request.body)?;
            db.place(&place.posts, &place.add, &place.remove, place.only)?;
            ok(json!({}))
        }
        ("POST", "/api/ahead") => {
            let Ahead { posts } = serde_json::from_str(request.body)?;
            if worker.media_ahead() {
                let found = posts.into_iter().filter_map(|id| db.post(id).ok());
                let plays = found.filter(|post| post.kind != "photo").map(on_instagram);
                worker.player.prepare(plays.collect());
            }
            ok(json!({}))
        }
        ("POST", "/api/undo") => ok(json!({"undone": db.undo()?})),
        ("POST", "/api/redo") => ok(json!({"redone": db.redo()?})),
        ("POST", "/api/prompt") => {
            let ask: Ask = serde_json::from_str(request.body)?;
            let preset = PRESETS.iter().find(|(name, _)| *name == ask.preset);
            let (label, prompt) = match (preset, ask.text.trim()) {
                (Some((name, prompt)), _) => (*name, *prompt),
                (None, "") => return Err("Write a prompt or choose a preset.".into()),
                (None, text) => ("Custom", text),
            };
            for post in ask.posts {
                worker.add(Job::Prompt {
                    post,
                    label: label.to_string(),
                    prompt: prompt.to_string(),
                })?;
            }
            ok(json!({}))
        }
        ("POST", path) if path.starts_with("/api/runbook/") && path.ends_with("/develop") => {
            let post = path.trim_start_matches("/api/runbook/");
            let post = post.trim_end_matches("/develop").parse()?;
            worker.add(Job::Develop { post })?;
            ok(json!({}))
        }
        ("POST", "/api/import") => {
            let chosen = serde_json::from_str(request.body)
                .map_err(|_| "That is not a JSON file. Choose saved_posts.json.")?;
            let done = worker.updater.from_file(db, &chosen)?;
            ok(json!({"read": done.read, "new": done.new}))
        }
        ("POST", "/api/update") => {
            let Update { full } = serde_json::from_str(request.body)?;
            worker.updater.start(full)?;
            ok(json!({}))
        }
        ("POST", "/api/update/stop") => {
            worker.updater.stop();
            ok(json!({}))
        }
        // Asked before a run, so that nothing starts which cannot end.
        ("POST", "/api/make/plan") => {
            let Make { posts } = serde_json::from_str(request.body)?;
            ok(json!({"plan": db.plan(&posts)?, "missing": worker.maker.missing()?}))
        }
        ("POST", "/api/make") => {
            let Make { posts } = serde_json::from_str(request.body)?;
            let reels = db.plan(&posts)?.reels;
            if reels.is_empty() {
                return Err("None of these can become a runbook.".into());
            }
            worker.maker.make(reels)?;
            ok(json!({}))
        }
        ("POST", "/api/make/stop") => {
            worker.maker.stop();
            ok(json!({}))
        }
        ("POST", "/api/ask") => {
            let asked: Question = serde_json::from_str(request.body)?;
            worker.asker.start(&asked.question, asked.conversation)?;
            ok(json!({}))
        }
        ("POST", "/api/ask/stop") => {
            worker.asker.stop();
            ok(json!({}))
        }
        ("POST", "/api/asked/apply") => {
            let Apply { question, picks } = serde_json::from_str(request.body)?;
            db.apply_changes(question, &picks)?;
            ok(json!({}))
        }
        ("POST", path) if path.starts_with("/api/asked/delete/") => {
            db.forget_conversation(path.trim_start_matches("/api/asked/delete/").parse()?)?;
            ok(json!({}))
        }
        ("POST", "/api/organise") => {
            let Organise { posts, note } = serde_json::from_str(request.body)?;
            worker.add(Job::Organise { posts, note })?;
            ok(json!({}))
        }
        ("GET", "/api/tidy") => {
            let section: Section = match value("section").as_str() {
                "runbooks" => Section::Runbooks,
                _ => Section::Posts,
            };
            ok(match value("part").as_str() {
                "size" => {
                    let within = value("within").parse().ok();
                    serde_json::to_value(db.tidy_size(section, within)?)?
                }
                _ => serde_json::to_value(db.tidy_view(section)?)?,
            })
        }
        ("POST", "/api/tidy") => {
            let Tidy { section, action } = serde_json::from_str(request.body)?;
            match action {
                TidyAction::Start { note, within } => {
                    // Before the waiting plan is replaced.
                    db.tidy_size(section, within)?;
                    let run = Run::New { note, within };
                    worker.add(Job::Tidy { section, run })?
                }
                TidyAction::Continue => {
                    let run = Run::Continue;
                    worker.add(Job::Tidy { section, run })?
                }
                TidyAction::Choose { choices } => {
                    db.choose(section, &choices)?;
                    return ok(serde_json::to_value(db.tidy_view(section)?)?);
                }
                TidyAction::Discard => db.discard_plan(section)?,
                TidyAction::Restore => db.restore_plan(section)?,
                TidyAction::Apply => db.tidy(section)?,
            }
            ok(json!({}))
        }
        ("POST", "/api/stop") => {
            worker.stop();
            ok(json!({}))
        }
        ("POST", "/api/proposals") => match serde_json::from_str(request.body)? {
            Review::Apply { ids } => ok(json!({"changed": db.apply(&ids)?})),
            Review::Dismiss { ids } => {
                db.dismiss(&ids)?;
                ok(json!({}))
            }
            Review::Restore { suggestions } => {
                for s in suggestions {
                    db.suggest(s.post, s.from, &s.into)?;
                }
                ok(json!({}))
            }
        },
        ("POST", path) if path.starts_with("/api/results/delete/") => {
            db.delete_result(path.trim_start_matches("/api/results/delete/").parse()?)?;
            ok(json!({}))
        }
        _ => Ok(reply(404, "text/plain", "not found")),
    }
}

fn decode(value: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = value.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = tail
            .get(..2)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (first, hex) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &tail[2..];
                continue;
            }
            (b'+', _) => bytes.push(b' '),
            (other, _) => bytes.push(other),
        }
        rest = tail;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Event, Kind};
    use crate::{import, runbooks, sample, test_dir};

    fn request<'a>(
        method: &'a str,
        url: &'a str,
        origin: Option<&'a str>,
        body: &'a str,
    ) -> Request<'a> {
        Request {
            method,
            url,
            host: "127.0.0.1:8737",
            origin,
            body,
        }
    }

    /// Its AI command does not exist, so no test can reach a real one.
    fn worker(data: &std::path::Path) -> Worker {
        Worker::start(Config::for_tests(data)).unwrap()
    }

    #[test]
    fn refuses_other_sites_and_changes_nothing() {
        let dir = test_dir("server-origin");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        let worker = worker(&dir);
        let body = r#"{"action":"create","name":"X"}"#;
        for origin in [Some("https://evil.example"), Some("null"), None] {
            let got = handle(
                &mut db,
                &worker,
                8737,
                &request("POST", "/api/groups", origin, body),
            );
            assert_eq!(got.status, 403);
        }
        let mut rebound = request("GET", "/api/posts", None, "");
        rebound.host = "evil.example:8737";
        assert_eq!(handle(&mut db, &worker, 8737, &rebound).status, 403);
        assert!(db.groups(Section::Posts).unwrap().is_empty());
        let own = request("POST", "/api/groups", Some("http://127.0.0.1:8737"), body);
        assert_eq!(handle(&mut db, &worker, 8737, &own).status, 200);
    }

    #[test]
    fn plays_only_posts_of_the_library() {
        let dir = test_dir("server-media");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let post = db.posts(&Filter::default()).unwrap().remove(0);
        let asked = |url: &str| media(&db, &request("GET", url, None, ""), Some("bytes=5-"));
        let Some(Media::List(listed)) = asked(&format!("/api/media/{}", post.id)) else {
            panic!("no list");
        };
        assert_eq!(listed, on_instagram(post.clone()));
        let Some(Media::File(file)) = asked(&format!("/media/{}/2/picture", post.id)) else {
            panic!("no file");
        };
        assert_eq!((file.post, file.slide), (on_instagram(post), 2));
        assert_eq!((file.part, file.range), (Part::Picture, Some((5, None))));
        for other in [
            "/api/media/99999",
            "/api/media/x",
            "/media/99999/0/film",
            "/media/1/x/film",
            "/media/1/0/other",
            "/media/",
            "/api/posts",
        ] {
            assert!(asked(other).is_none(), "{other}");
        }
    }

    /// An address of Instagram takes seconds to find. The page has to go on meanwhile, and other websites get nothing.
    #[test]
    fn looking_up_a_post_does_not_hold_up_the_page() {
        let dir = test_dir("server-media-slow");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let id = db.posts(&Filter::default()).unwrap().remove(0).id;
        let config = Config {
            media_command: playing::tests::slow(&dir),
            ..Config::for_tests(&dir)
        };
        let server = tiny_http::Server::http(("127.0.0.1", 0)).unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let worker = Worker::start(config).unwrap();
        std::thread::spawn(move || answer_all(&server, &mut db, &worker, port).unwrap());
        let ask = |url: &str, more: &str| {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                stream,
                "GET {url} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{more}\r\n"
            )
            .unwrap();
            stream
        };
        let read = |mut stream: std::net::TcpStream| {
            // The start is enough. The connection stays open until this side closes it.
            let mut start = [0; 12];
            std::io::Read::read_exact(&mut stream, &mut start).unwrap();
            String::from_utf8_lossy(&start).into_owned()
        };
        let url = format!("/api/media/{id}");
        let started = std::time::Instant::now();
        let slow = ask(&url, "Sec-Fetch-Site: same-origin\r\n");
        assert!(read(ask("/", "")).starts_with("HTTP/1.1 200"));
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert!(read(ask(&url, "Sec-Fetch-Site: cross-site\r\n")).starts_with("HTTP/1.1 404"));
        assert!(read(slow).starts_with("HTTP/1.1 400"));
        assert!(started.elapsed() >= std::time::Duration::from_secs(2));
    }

    #[test]
    fn serves_every_icon_the_page_names() {
        let dir = test_dir("server-icons");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        let worker = worker(&dir);
        let mut get = |url| handle(&mut db, &worker, 8737, &request("GET", url, None, ""));
        let page = String::from_utf8(get("/").body).unwrap();
        assert!(page.contains(r#"<img class="logo" src="/favicon.png" alt="">Reel Runbooks</h1>"#));
        for (rel, url) in [("icon", "/favicon.png"), ("apple-touch-icon", "/icon.png")] {
            assert!(page.contains(&format!(r#"<link rel="{rel}" href="{url}""#)));
            let icon = get(url);
            assert_eq!((icon.status, icon.kind), (200, "image/png"));
            assert!(icon.body.starts_with(b"\x89PNG"));
        }
    }

    #[test]
    fn serves_search_pictures_and_comments() {
        let dir = test_dir("server-api");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("data/app.db"), &dir.join("data")).unwrap();
        let worker = worker(&dir.join("data"));
        import::run(&mut db, &dir.join("export")).unwrap();
        let mut get = |url| handle(&mut db, &worker, 8737, &request("GET", url, None, ""));
        let found: serde_json::Value =
            serde_json::from_slice(&get("/api/posts?q=miso%20nood").body).unwrap();
        assert_eq!(found.as_array().unwrap().len(), 1);
        assert_eq!(get("/picture/SAMPLE00").kind, "image/jpeg");
        assert_eq!(get("/picture/SAMPLE11").status, 404);
        assert_eq!(get("/picture/../library.db").status, 404);
        let id = found[0]["id"].as_i64().unwrap();
        let url = format!("/api/post/{id}");
        let comments = handle(&mut db, &worker, 8737, &request("GET", &url, None, ""));
        assert!(String::from_utf8(comments.body).unwrap().contains("sesame"));
    }

    #[test]
    fn shows_what_happened_in_all_and_to_one_post() {
        let dir = test_dir("server-activity");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let id = db.posts(&Filter::default()).unwrap().remove(0).id;
        db.log(Event::new(Kind::Runbook, "New runbook").post(id));
        let worker = worker(&dir);
        let mut get = |url: &str| -> (u16, serde_json::Value) {
            let got = handle(&mut db, &worker, 8737, &request("GET", url, None, ""));
            (got.status, serde_json::from_slice(&got.body).unwrap())
        };
        let all = get("/api/activity?only=").1;
        assert_eq!(all["entries"][0]["title"], "New runbook");
        assert_eq!(all["entries"][0]["post"]["id"], id);
        assert_eq!(all["entries"][1]["kind"], "import");
        assert!(all["totals"].is_array());
        let older = format!("/api/activity?before={}", all["entries"][0]["id"]);
        let older = get(&older).1;
        assert_eq!(
            (&older["entries"][0]["kind"], older["totals"].is_null()),
            (&json!("import"), true)
        );
        assert_eq!(get("/api/activity?only=other").0, 400);
        assert_eq!(get(&format!("/api/related/{id}")), (200, json!([])));
        let post = get(&format!("/api/post/{id}")).1;
        assert_eq!(post["activity"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn an_update_that_is_not_set_up_says_so() {
        let dir = test_dir("server-update");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        let worker = worker(&dir);
        let own = Some("http://127.0.0.1:8737");
        let mut send = |method, url, origin, body| {
            let got = handle(&mut db, &worker, 8737, &request(method, url, origin, body));
            (got.status, String::from_utf8(got.body).unwrap())
        };
        let (status, why) = send("POST", "/api/update", own, r#"{"full":false}"#);
        assert_eq!(status, 400);
        assert!(why.contains("update_command"), "{why}");
        assert_eq!(
            send("POST", "/api/update", None, r#"{"full":false}"#).0,
            403
        );
        assert_eq!(send("POST", "/api/update/stop", own, "{}").0, 200);
        let ai: serde_json::Value =
            serde_json::from_str(&send("GET", "/api/ai", None, "").1).unwrap();
        assert_eq!(ai["updating"]["running"], false);
        assert!(
            ai["update_unavailable"]
                .as_str()
                .unwrap()
                .contains("update_command")
        );
        assert_eq!(ai["updated"], json!({"any": null, "full": null}));
    }

    #[test]
    fn asks_lists_opens_and_deletes_a_conversation() {
        let reply = r#"case "$IN" in *"Do not answer it"*) echo '{"structured_output":{"terms":["miso"],"folders":[]}}';;
            *) echo '{"structured_output":{"enough":true,"parts":[{"text":"Noodles","rows":[0]}]}}';; esac"#;
        let (_, mut db, worker, _) = crate::ai::tests::setup("server-ask", reply);
        let own = Some("http://127.0.0.1:8737");
        let mut send = |method, url: &str, origin, body| {
            let got = handle(&mut db, &worker, 8737, &request(method, url, origin, body));
            let body: serde_json::Value = serde_json::from_slice(&got.body).unwrap_or_default();
            (got.status, body)
        };
        let body = r#"{"question":"What can I cook?"}"#;
        assert_eq!(send("POST", "/api/ask", None, body).0, 403);
        assert_eq!(send("POST", "/api/ask", own, r#"{"question":" "}"#).0, 400);
        assert_eq!(send("POST", "/api/ask", own, body).0, 200);
        for _ in 0..200 {
            if send("GET", "/api/ai", None, "").1["asking"]["running"] == false {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let list = send("GET", "/api/asked", None, "").1;
        assert_eq!(list[0]["question"], "What can I cook?");
        let one = format!("/api/asked/{}", list[0]["id"]);
        let turn = send("GET", &one, None, "").1["turns"][0].clone();
        assert!(turn["parts"][0]["sources"][0]["shortcode"].is_string());
        assert_eq!(send("POST", "/api/ask/stop", own, "{}").0, 200);
        let delete = format!("/api/asked/delete/{}", list[0]["id"]);
        assert_eq!(send("POST", &delete, None, "{}").0, 403);
        assert_eq!(send("POST", &delete, own, "{}").0, 200);
        assert_eq!(send("GET", &one, None, "").0, 400);
    }

    #[test]
    fn imports_the_posts_of_a_chosen_file_once() {
        let dir = test_dir("server-import");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        let worker = Worker::start(Config::for_tests(&dir)).unwrap();
        let mut send = |origin, body: &str| {
            let got = handle(
                &mut db,
                &worker,
                8737,
                &request("POST", "/api/import", origin, body),
            );
            (got.status, String::from_utf8(got.body).unwrap())
        };
        let own = Some("http://127.0.0.1:8737");
        let file = r#"{"posts":[{"timestamp":100,"label_values":[{"label":"URL","value":"https://www.instagram.com/p/AAA/"}]}],"collections":[{"label_values":[{"label":"Name","value":"Art"},{"title":"Media","dict":[{"dict":[{"label":"URL","value":"https://www.instagram.com/p/AAA/"}]}]}]}]}"#;
        assert_eq!(send(None, file).0, 403);
        assert_eq!(send(own, file), (200, r#"{"new":1,"read":1}"#.to_string()));
        assert_eq!(send(own, file), (200, r#"{"new":0,"read":1}"#.to_string()));
        for wrong in [
            r#"{"saved_saved_collections":[]}"#,
            r#"[{"label_values":[]}]"#,
        ] {
            let (status, why) = send(own, wrong);
            assert_eq!(status, 400, "{wrong}");
            assert!(why.contains("saved_posts.json"), "{why}");
        }
        assert_eq!(db.groups(Section::Posts).unwrap().len(), 1);
        assert_eq!(db.posts(&Filter::default()).unwrap().len(), 1);
        assert!(most_bytes("/api/import") > 50_000_000 && most_bytes("/api/groups") == 1_000_000);
    }

    #[test]
    fn a_plan_is_reviewed_chosen_from_and_applied() {
        let dir = test_dir("server-tidy");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let worker = worker(&dir);
        let ids: Vec<i64> = db
            .groups(Section::Posts)
            .unwrap()
            .iter()
            .map(|g| g.id)
            .collect();
        let homes: Vec<(i64, &str, &[&str])> =
            ids.iter().map(|id| (*id, "life", &[][..])).collect();
        let plan = crate::tidy::tests::plan(&[("life", "Life", "")], &homes);
        db.save_plan(Section::Posts, "", &plan).unwrap();
        db.plan_state(Section::Posts, crate::tidy::State::Ready, None)
            .unwrap();
        let mut send = |method: &str, url: &str, body: &str| {
            let own = Some("http://127.0.0.1:8737");
            let got = handle(&mut db, &worker, 8737, &request(method, url, own, body));
            let body: serde_json::Value = serde_json::from_slice(&got.body).unwrap();
            (got.status, body)
        };
        let state =
            json!({"state": "ready", "reason": null, "used": null, "within": null, "note": ""});
        assert_eq!(
            send("GET", "/api/ai", "").1["plans"],
            json!({"posts": state, "runbooks": null})
        );
        assert_eq!(send("GET", "/api/tidy?part=size", "").1["folders"], 3);
        let view = send("GET", "/api/tidy", "").1;
        assert_eq!(
            (
                view["before"].as_array().unwrap().len(),
                view["after"].as_array().unwrap().len()
            ),
            (3, 1)
        );
        assert_eq!(view["after"][0]["name"], "Life");
        let choices = json!({"action": "choose", "choices": {"folders": [ids[0]], "names": {"life": "Living"}}});
        let chosen = send("POST", "/api/tidy", &choices.to_string());
        assert_eq!(
            (chosen.0, chosen.1["after"].as_array().unwrap().len()),
            (200, 2)
        );
        assert_eq!(
            send("GET", "/api/tidy", "").1["choices"]["folders"],
            json!([ids[0]])
        );
        for (action, status) in [
            ("discard", 200),
            ("apply", 400),
            ("restore", 200),
            ("apply", 200),
            ("apply", 400),
        ] {
            let body = json!({"action": action}).to_string();
            assert_eq!(send("POST", "/api/tidy", &body).0, status, "{action}");
        }
        let groups = send("GET", "/api/groups", "").1;
        assert_eq!(
            (&groups["undo"], &groups["new"]),
            (&json!("Tidied the folders of posts"), &json!([]))
        );
        assert_eq!(send("GET", "/api/tidy?section=runbooks", "").0, 400);
    }

    #[test]
    fn dismissed_suggestions_can_come_back() {
        let dir = test_dir("server-restore");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let worker = worker(&dir);
        db.suggest(12, None, "Food").unwrap();
        let mut send = |method: &str, url: &str, body: &str| -> serde_json::Value {
            let own = Some("http://127.0.0.1:8737");
            let got = handle(&mut db, &worker, 8737, &request(method, url, own, body));
            assert_eq!(got.status, 200);
            serde_json::from_slice(&got.body).unwrap()
        };
        let before = send("GET", "/api/ai", "")["proposals"].clone();
        let one = &before[0];
        assert_eq!((&one["from"], &one["into"]), (&json!(null), &json!("Food")));
        send(
            "POST",
            "/api/proposals",
            &json!({"action": "dismiss", "ids": [one["id"]]}).to_string(),
        );
        assert_eq!(send("GET", "/api/ai", "")["proposals"], json!([]));
        let suggestions = json!([{"post": one["post"], "from": one["from"], "into": one["into"]}]);
        send(
            "POST",
            "/api/proposals",
            &json!({"action": "restore", "suggestions": suggestions}).to_string(),
        );
        assert_eq!(
            send("GET", "/api/ai", "")["proposals"][0]["change"],
            one["change"]
        );
    }

    #[test]
    fn serves_runbooks_apart_from_posts() {
        let dir = test_dir("server-runbooks");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let worker = worker(&dir);
        let post = db.posts(&Filter::default()).unwrap().remove(0);
        runbooks::tests::tables(&db);
        runbooks::tests::add(
            &db,
            &post.shortcode,
            "Undo",
            "coding",
            &["git"],
            "### Tab: Go",
        );
        db.save_result(post.id, FULLER, "", "Longer", true, None)
            .unwrap();
        db.save_result(post.id, "Summary", "", "Short", true, None)
            .unwrap();
        let mut get = |url: &str| {
            let got = handle(&mut db, &worker, 8737, &request("GET", url, None, ""));
            let body = serde_json::from_slice(&got.body).unwrap_or(serde_json::Value::Null);
            (got.status, body)
        };
        let groups = get("/api/groups?section=runbooks").1;
        assert_eq!(
            (&groups["total"], &groups["unsorted"]),
            (&json!(1), &json!(0))
        );
        let git = groups["groups"][1]["id"].as_i64().unwrap();
        assert_eq!(groups["groups"][1]["path"], "Coding / Git");
        assert_eq!(
            get(&format!("/api/runbooks?group={git}")).1[0]["title"],
            "Undo"
        );
        assert_eq!(get("/api/runbooks?q=nothing").1, json!([]));
        let posts = get("/api/groups").1.to_string();
        assert!(!posts.contains("Coding"));
        let own = get(&format!("/api/post/{}", post.id)).1;
        assert_eq!(own["runbook"], "Undo");
        assert_eq!(own["results"].as_array().unwrap().len(), 1);
        assert_eq!(own["results"][0]["label"], "Summary");
        let full = get(&format!("/api/runbook/{}", post.id)).1;
        assert_eq!(full["text"]["steps"], "### Tab: Go");
        assert_eq!(full["results"][0]["text"], "Longer");
        // Without reel-runbooks there is no prompt, and the message names the command.
        let (status, body) = get(&format!("/api/runbook/{}/prompt", post.id));
        assert_ne!(status, 200);
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("/nonexistent/runbooks")
        );
    }

    #[test]
    fn lists_what_is_not_made_and_makes_only_videos() {
        let dir = test_dir("server-make");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        runbooks::tests::tables(&db);
        let worker = worker(&dir);
        let mut ask = |method, url, body| {
            let origin = Some("http://127.0.0.1:8737");
            let reply = handle(&mut db, &worker, 8737, &request(method, url, origin, body));
            let value: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
            (reply.status, value)
        };
        let (_, waiting) = ask("GET", "/api/unmade?which=waiting", "");
        let waiting = waiting.as_array().unwrap();
        assert!(!waiting.is_empty() && waiting.iter().all(|p| p["kind"] == "video"));
        let (_, groups) = ask("GET", "/api/groups?section=runbooks", "");
        let counts = json!({"waiting": waiting.len(), "unavailable": 0, "skipped": 0});
        assert_eq!(groups["unmade"], counts);
        assert_eq!(ask("GET", "/api/unmade?which=other", "").0, 400);
        let (_, posts) = ask("GET", "/api/posts?type=photo", "");
        let photo = json!({"posts": [posts[0]["id"]]}).to_string();
        let (_, answer) = ask("POST", "/api/make/plan", &photo);
        assert_eq!(answer["plan"]["others"], json!([posts[0]["id"]]));
        assert_eq!(answer["missing"][0]["name"], "reel-runbooks");
        assert_eq!(ask("POST", "/api/make", &photo).0, 400);
        let video = json!({"posts": [waiting[0]["id"]]}).to_string();
        let (status, answer) = ask("POST", "/api/make", &video);
        assert_eq!(status, 400);
        assert!(answer["error"].as_str().unwrap().contains("install.sh"));
        assert_eq!(ask("GET", "/api/ai", "").1["making"]["queue"], json!([]));
        let code = waiting[0]["shortcode"].as_str().unwrap();
        db.conn
            .execute(
                "INSERT INTO reels VALUES (?, 'u', 'by', 'cap', '', 'skipped')",
                [code],
            )
            .unwrap();
        let url = format!("/api/post/{}", waiting[0]["id"]);
        let reply = handle(&mut db, &worker, 8737, &request("GET", &url, None, ""));
        let post: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
        assert_eq!(post["reel_status"], "skipped");
    }

    /// tiny_http can give more connections to its threads than there are, and the rest wait for one to close.
    #[test]
    fn lets_go_of_a_connection_after_each_answer() {
        use std::io::Read;
        let dir = test_dir("server-close");
        let server = tiny_http::Server::http(("127.0.0.1", 0)).unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        std::thread::spawn(move || {
            let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
            answer_all(&server, &mut db, &worker(&dir), port).unwrap();
        });
        let mut streams: Vec<_> = (0..12)
            .map(|_| std::net::TcpStream::connect(("127.0.0.1", port)).unwrap())
            .collect();
        for stream in &mut streams {
            let limit = std::time::Duration::from_secs(2);
            stream.set_read_timeout(Some(limit)).unwrap();
            write!(stream, "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
        }
        // Like a browser, each one closes when it has its answer. That lets the next one in.
        for mut stream in streams {
            let mut head = [0; 600];
            stream.read_exact(&mut head).unwrap();
            let head = String::from_utf8_lossy(&head).to_lowercase();
            assert!(head.starts_with("http/1.1 200") && head.contains("connection: close"));
            assert!(head.contains("default-src 'self'; frame-src https://www.instagram.com;"));
        }
    }
}
