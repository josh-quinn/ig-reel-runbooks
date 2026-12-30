//! Plays videos and carousels without storing them. `yt-dlp` tells where Instagram keeps the files of a public post, without a
//! login, and `curl` fetches them while they play. The app passes the bytes on from memory: nothing is written to disk, and the
//! browser is told not to keep anything either (ADR 0013).

use crate::Result;
use crate::ai::{Output, output};
use crate::config::Config;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CURL: &str = "/usr/bin/curl";
/// The files of Instagram are at these hosts. Nothing else is fetched, whatever a post says.
const HOSTS: [&str; 2] = [".cdninstagram.com", ".fbcdn.net"];
const LOOKUP: Duration = Duration::from_secs(30);
/// How long Instagram is left alone after it refused.
const REST: Duration = Duration::from_secs(30 * 60);
/// How soon a post that Instagram did not give is asked for again.
const AGAIN: u64 = 10 * 60;
/// Posts that are got ready at the same time.
const WORKERS: usize = 3;
/// How much of a file is kept in memory to begin with, a few seconds of video, and for how many files.
const START: u64 = 512 * 1024;
const STARTS: usize = 128;
const WITHHELD: &str = "Instagram does not give this post to the app.";
/// An address is not used in its last minutes, so that a video does not end halfway.
const SPARE: u64 = 15 * 60;
/// A browser has six connections for the whole page. A paused video must not hold one, so it gets no more than it takes in at once.
const PIECE: u64 = 2 * 1024 * 1024;
/// How often and how fast to ask for the rest of a piece, for example while the network is away.
const TRIES: u32 = 30;
const PAUSE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 2 });
/// For an address that does not say how long it lasts.
const USUAL: u64 = 60 * 60;

/// One picture or video of a post.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slide {
    pub video: bool,
    #[serde(skip)]
    film: Option<String>,
    #[serde(skip)]
    picture: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Film,
    Picture,
}

#[derive(Default)]
struct State {
    /// By shortcode, with the second at which this is no longer used. No slides: Instagram did not give the post.
    known: HashMap<String, (Vec<Slide>, u64)>,
    /// Posts that are being looked up now.
    busy: HashSet<String>,
    /// Posts to get ready, the most wanted first.
    queue: VecDeque<Post>,
    workers: usize,
    /// The beginnings of files by address, the oldest first.
    starts: VecDeque<(String, Arc<Start>)>,
    /// Addresses whose start is being fetched now.
    filling: HashSet<String>,
    refused: Option<Instant>,
}

/// The first bytes of a file, so that it plays before Instagram has answered.
struct Start {
    kind: &'static str,
    total: u64,
    bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Post {
    pub shortcode: String,
    pub url: String,
}

#[derive(Clone)]
pub struct Player {
    shared: Arc<(Mutex<State>, Condvar)>,
    lookup: String,
    fetch: String,
}

impl Player {
    pub(crate) fn new(config: &Config) -> Player {
        Player {
            shared: Arc::default(),
            lookup: config.media_command.clone(),
            fetch: CURL.into(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Gets posts ready to play: where their files are, and the beginning of the first. This replaces the posts of the last call that
    /// were not begun, because the owner has moved on.
    pub fn prepare(&self, posts: Vec<Post>) {
        let mut state = self.state();
        state.queue = posts.into();
        for _ in 0..(WORKERS - state.workers).min(state.queue.len()) {
            state.workers += 1;
            let own = self.clone();
            std::thread::spawn(move || {
                while let Some(post) = own.next() {
                    // Pressing play tells what is wrong.
                    let _ = own.get_ready(&post);
                }
            });
        }
    }

    fn next(&self) -> Option<Post> {
        let mut state = self.state();
        let post = state.queue.pop_front();
        if post.is_none() {
            state.workers -= 1;
        }
        post
    }

    fn get_ready(&self, post: &Post) -> Result<()> {
        let slides = self.slides(post)?;
        let first = slides.first().ok_or("no slides")?;
        let (part, address) = match &first.film {
            Some(film) => (Part::Film, film),
            None => (Part::Picture, first.picture.as_ref().ok_or("no file")?),
        };
        if self.start_of(address).is_some() || !self.state().filling.insert(address.clone()) {
            return Ok(());
        }
        let start = self.fetch_start(part, address);
        let mut state = self.state();
        state.filling.remove(address);
        state.starts.push_back((address.clone(), Arc::new(start?)));
        if state.starts.len() > STARTS {
            state.starts.pop_front();
        }
        Ok(())
    }

    fn fetch_start(&self, part: Part, address: &str) -> Result<Start> {
        let mut from = Fetch::start(&self.fetch, address, Some((0, Some(START - 1))))?;
        let kind = from.kind_for(part).ok_or("not a file to show")?;
        let mut bytes = Vec::new();
        (&mut from.body).take(from.length).read_to_end(&mut bytes)?;
        if bytes.is_empty() {
            return Err("an empty file".into());
        }
        let total = from.total;
        Ok(Start { kind, total, bytes })
    }

    fn start_of(&self, address: &str) -> Option<Arc<Start>> {
        let state = self.state();
        let found = state.starts.iter().find(|(a, _)| a == address);
        found.map(|(_, start)| start.clone())
    }

    /// The pictures and videos of a post, in their order. Takes a few seconds the first time.
    pub fn slides(&self, post: &Post) -> Result<Vec<Slide>> {
        let mut state = self.state();
        loop {
            state.known.retain(|_, (_, until)| *until > now());
            if let Some((slides, _)) = state.known.get(&post.shortcode) {
                return if slides.is_empty() {
                    Err(WITHHELD.into())
                } else {
                    Ok(slides.clone())
                };
            }
            if state.refused.is_some_and(|at| at.elapsed() < REST) {
                return Err("Instagram refused the last request.".into());
            }
            if state.busy.insert(post.shortcode.clone()) {
                break;
            }
            state = self.shared.1.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        drop(state);
        let found = self.look_up(&post.url);
        let mut state = self.state();
        state.busy.remove(&post.shortcode);
        self.shared.1.notify_all();
        let (slides, said) = found?;
        if slides.is_empty() && is_refusal(&said) {
            state.refused = Some(Instant::now());
            state.queue.clear();
            return Err(WITHHELD.into());
        }
        let addresses = slides.iter().flat_map(|s| [&s.film, &s.picture]).flatten();
        let until = match addresses.map(|a| expires(a)).min() {
            Some(end) => end.saturating_sub(SPARE),
            None => now() + AGAIN,
        };
        let known = (slides.clone(), until);
        state.known.insert(post.shortcode.clone(), known);
        if slides.is_empty() {
            return Err(WITHHELD.into());
        }
        Ok(slides)
    }

    /// What was found, and what the program said about it.
    fn look_up(&self, url: &str) -> Result<(Vec<Slide>, String)> {
        if !url.starts_with("https://www.instagram.com/") {
            return Err("This post is not on Instagram.".into());
        }
        let mut command = Command::new(&self.lookup);
        command.args([
            "--ignore-config",
            "--no-cookies-from-browser",
            "--no-cache-dir",
            "--no-warnings",
            // Pictures of a carousel have no video.
            "--ignore-no-formats-error",
            "--dump-single-json",
            "--",
            url,
        ]);
        let Output { out, err, .. } = output(command, String::new(), LOOKUP, || false)?;
        let found = serde_json::from_str(&out).unwrap_or_default();
        Ok((read(&found), err))
    }

    /// Writes one file of a post as a whole HTTP reply, while it is being fetched.
    pub fn send(&self, wanted: &Wanted, out: &mut dyn Write) {
        for again in [true, false] {
            let address = self.slides(&wanted.post).ok().and_then(|slides| {
                let slide = slides.into_iter().nth(wanted.slide)?;
                match wanted.part {
                    Part::Film => slide.film,
                    Part::Picture => slide.picture,
                }
            });
            let Some(address) = address else { break };
            match self.pass_on(&address, wanted, out) {
                // An address can end early. Then a new one is looked up, once.
                Err(Failed::BeforeStart) if again => {
                    self.state().known.remove(&wanted.post.shortcode);
                }
                Err(Failed::BeforeStart) => break,
                _ => return,
            }
        }
        let _ = out.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n");
        let _ = out.flush();
    }

    fn pass_on(
        &self,
        address: &str,
        wanted: &Wanted,
        out: &mut dyn Write,
    ) -> std::result::Result<(), Failed> {
        let ready = self.start_of(address);
        let (first, last) = match wanted.range {
            Some((first, last)) => (
                first,
                last.unwrap_or(u64::MAX)
                    .min(first.saturating_add(PIECE - 1)),
            ),
            None => (0, u64::MAX),
        };
        let ready = ready.filter(|start| first < start.bytes.len() as u64);
        let mut from = None;
        let (status, kind, length, total) = if let Some(start) = &ready {
            // A piece ends where the memory does. The browser asks for the next one while this plays.
            let end = match wanted.range {
                Some(_) => start.bytes.len() as u64,
                None => start.total,
            };
            let status = if wanted.range.is_some() { 206 } else { 200 };
            (
                status,
                start.kind,
                end.min(last.saturating_add(1)) - first,
                start.total,
            )
        } else {
            let range = wanted.range.map(|_| (first, Some(last)));
            let fetch =
                Fetch::start(&self.fetch, address, range).map_err(|_| Failed::BeforeStart)?;
            let kind = fetch.kind_for(wanted.part).ok_or(Failed::BeforeStart)?;
            let head = (fetch.status, kind, fetch.length, fetch.total);
            from = Some(fetch);
            head
        };
        let mut head = format!(
            "HTTP/1.1 {status} {}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
            if status == 206 {
                "Partial Content"
            } else {
                "OK"
            }
        );
        if status == 206 {
            let last = first + length.max(1) - 1;
            head += &format!("Content-Range: bytes {first}-{last}/{total}\r\n");
        }
        head += "\r\n";
        let gone = |_| Failed::Halfway;
        out.write_all(head.as_bytes()).map_err(gone)?;
        let (mut sent, mut buffer) = (0, vec![0; 64 * 1024]);
        if let Some(start) = &ready {
            let bytes = &start.bytes[first as usize..];
            let bytes = &bytes[..bytes.len().min(length as usize)];
            out.write_all(bytes).map_err(gone)?;
            sent = bytes.len() as u64;
        }
        let mut tries = 0;
        loop {
            while let (Some(from), true) = (&mut from, sent < length) {
                let most = usize::try_from(length - sent)
                    .unwrap_or(usize::MAX)
                    .min(buffer.len());
                let Ok(count @ 1..) = from.body.read(&mut buffer[..most]) else {
                    break;
                };
                // A browser that wants another place of the video goes away.
                out.write_all(&buffer[..count]).map_err(gone)?;
                (sent, tries) = (sent + count as u64, 0);
            }
            if sent == length {
                return out.flush().map_err(gone);
            }
            // Only the start was in memory, or the connection ended early. The rest has to come, because the browser would wait for it without an end.
            let rest = (first + sent, Some(first + length - 1));
            loop {
                if tries == TRIES {
                    return Err(Failed::Halfway);
                }
                if tries > 0 {
                    std::thread::sleep(PAUSE);
                }
                tries += 1;
                match Fetch::start(&self.fetch, address, Some(rest)) {
                    Ok(next) if next.status == 206 && next.first == rest.0 => {
                        from = Some(next);
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}

enum Failed {
    BeforeStart,
    Halfway,
}

/// One file of a post, as the page asks for it.
pub struct Wanted {
    pub post: Post,
    pub slide: usize,
    pub part: Part,
    pub range: Option<(u64, Option<u64>)>,
}

/// `bytes=5-` and `bytes=5-9`. Anything else is answered with the whole file, as HTTP allows.
pub fn range(header: &str) -> Option<(u64, Option<u64>)> {
    let (first, last) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    let first = first.parse().ok()?;
    match last {
        "" => Some((first, None)),
        last => last
            .parse()
            .ok()
            .filter(|l| *l >= first)
            .map(|l| (first, Some(l))),
    }
}

/// A running `curl`, past the head of the reply. It ends with this value.
struct Fetch {
    child: std::process::Child,
    body: BufReader<std::process::ChildStdout>,
    status: u16,
    kind: String,
    length: u64,
    first: u64,
    total: u64,
}

impl Drop for Fetch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Fetch {
    fn start(program: &str, address: &str, range: Option<(u64, Option<u64>)>) -> Result<Fetch> {
        if !is_instagrams(address) {
            return Err("That is not a file of Instagram.".into());
        }
        let mut command = Command::new(program);
        // The first one keeps settings of the owner's own curl out.
        command.args(["--disable", "--silent", "--include", "--proto", "=https"]);
        command.args(["--connect-timeout", "10", "--max-redirs", "0"]);
        // A connection that brings nothing for this long has ended.
        command.args(["--speed-limit", "1", "--speed-time", "15"]);
        if let Some((first, last)) = range {
            let last = last.map(|l| l.to_string()).unwrap_or_default();
            command.args(["--range", &format!("{first}-{last}")]);
        }
        let mut child = command
            .args(["--url", address])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let body = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let mut fetch = Fetch {
            child,
            body,
            status: 0,
            kind: String::new(),
            length: 0,
            first: 0,
            total: 0,
        };
        fetch.read_head()?;
        Ok(fetch)
    }

    fn read_head(&mut self) -> Result<()> {
        let mut line = String::new();
        self.body.read_line(&mut line)?;
        let status = line.split(' ').nth(1).and_then(|s| s.trim().parse().ok());
        self.status = status.ok_or("no answer")?;
        let mut length = None;
        loop {
            line.clear();
            if self.body.read_line(&mut line)? == 0 {
                return Err("The answer ended early.".into());
            }
            let Some((name, value)) = line.trim().split_once(':') else {
                break;
            };
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = Some(value.parse()?),
                "content-type" => self.kind = value.to_ascii_lowercase(),
                "content-range" => {
                    let parts = value.strip_prefix("bytes ").and_then(|v| v.split_once('/'));
                    let (range, total) = parts.ok_or("an unknown range")?;
                    let first = range.split('-').next().unwrap_or_default();
                    (self.first, self.total) = (first.parse()?, total.parse()?);
                }
                _ => {}
            }
        }
        match (self.status, length) {
            (200, Some(length)) => (self.length, self.total) = (length, length),
            (206, Some(length)) => self.length = length,
            _ => return Err(format!("Instagram answered {}.", self.status).into()),
        }
        Ok(())
    }

    /// The kind to tell the browser. A picture has to be one that it shows as a plain picture.
    fn kind_for(&self, part: Part) -> Option<&'static str> {
        if part == Part::Film {
            return Some("video/mp4");
        }
        ["image/jpeg", "image/webp", "image/png", "image/heic"]
            .into_iter()
            .find(|kind| self.kind.starts_with(kind))
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map(|d| d.as_secs()).unwrap_or(0)
}

fn is_instagrams(address: &str) -> bool {
    let host = address
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next());
    host.is_some_and(|host| {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
        host.chars().all(plain) && HOSTS.iter().any(|h| host.ends_with(h))
    })
}

/// The second after which Instagram no longer gives the file. It is in the address, as a hexadecimal number.
fn expires(address: &str) -> u64 {
    let query = address.split_once('?').map_or("", |(_, q)| q);
    let mut pairs = query.split('&').filter_map(|p| p.split_once('='));
    let said = pairs.find(|(k, _)| *k == "oe").map(|(_, v)| v);
    said.and_then(|v| u64::from_str_radix(v, 16).ok())
        .unwrap_or_else(|| now() + USUAL)
}

/// Too many requests, or a login instead of an answer. A post that is private or gone says something else.
fn is_refusal(said: &str) -> bool {
    let said = said.to_lowercase();
    ["rate-limit", "rate limit", "429", "too many requests"]
        .iter()
        .any(|sign| said.contains(sign))
}

fn read(found: &Value) -> Vec<Slide> {
    let one = std::slice::from_ref(found);
    let entries = found["entries"].as_array().map_or(one, |all| all);
    entries.iter().filter_map(slide).collect()
}

fn slide(entry: &Value) -> Option<Slide> {
    let usable = |address: &Value| {
        let address = address.as_str().filter(|a| is_instagrams(a))?;
        Some(address.to_string())
    };
    // The best comes last. Those of DASH hold pictures without the sound, or the sound alone.
    let formats = entry["formats"].as_array().into_iter().flatten();
    let whole = formats.filter(|f| {
        let id = f["format_id"].as_str().unwrap_or_default();
        !id.starts_with("dash") && f["vcodec"] != "none"
    });
    let film = whole.filter_map(|f| usable(&f["url"])).next_back();
    let picture = usable(&entry["thumbnail"]);
    (film.is_some() || picture.is_some()).then_some(Slide {
        video: film.is_some(),
        film,
        picture,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_dir;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    fn script(dir: &Path, name: &str, text: &str) -> String {
        let file = dir.join(name);
        std::fs::write(
            &file,
            format!("#!/bin/sh\nDIR='{}'\n{text}\n", dir.display()),
        )
        .unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file.display().to_string()
    }

    /// A program that takes a while and finds nothing.
    pub(crate) fn slow(dir: &Path) -> String {
        script(dir, "slow", "sleep 2")
    }

    const FILM: &str = "https://scontent-a.cdninstagram.com/film.mp4?oe=FFFFFFFF";

    fn film(entry: &str) -> Value {
        json!({"format_id": entry, "url": FILM})
    }

    /// A player with stand-ins for both programs. The file is the 26 letters.
    pub(crate) fn player(name: &str, found: &Value, curl: &str) -> (Player, PathBuf) {
        let dir = test_dir(name);
        std::fs::write(dir.join("found"), found.to_string()).unwrap();
        std::fs::write(dir.join("letters"), "abcdefghijklmnopqrstuvwxyz").unwrap();
        let lookup = script(
            &dir,
            "lookup",
            "echo \"$@\" >> $DIR/looked; cat $DIR/found; cat $DIR/said >&2 2>/dev/null; true",
        );
        let fetch = script(
            &dir,
            "fetch",
            &format!("echo \"$@\" >> $DIR/fetched\nN=$(wc -l < $DIR/fetched)\n{curl}"),
        );
        let config = Config {
            media_command: lookup,
            ..Config::for_tests(&dir)
        };
        let player = Player {
            fetch,
            ..Player::new(&config)
        };
        (player, dir)
    }

    fn post(shortcode: &str) -> Post {
        Post {
            shortcode: shortcode.into(),
            url: format!("https://www.instagram.com/p/{shortcode}/"),
        }
    }

    fn wanted(range: Option<(u64, Option<u64>)>) -> Wanted {
        Wanted {
            post: post("AAA"),
            slide: 0,
            part: Part::Film,
            range,
        }
    }

    fn sent(player: &Player, wanted: &Wanted) -> String {
        let mut out = Vec::new();
        player.send(wanted, &mut out);
        String::from_utf8(out).unwrap()
    }

    fn count(dir: &Path, file: &str) -> usize {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        text.lines().count()
    }

    const ALL: &str = r"printf 'HTTP/2 200\r\ncontent-type: video/mp4\r\ncontent-length: 26\r\n\r\n'; cat $DIR/letters";

    #[test]
    fn takes_the_best_file_with_sound_and_the_pictures_of_a_carousel() {
        let found = json!({"entries": [
            {"formats": [film("1"), {"format_id": "2", "url": "https://x.cdninstagram.com/best.mp4"},
                         {"format_id": "dash-9v", "url": "https://x.cdninstagram.com/silent.mp4"}]},
            {"formats": [], "thumbnail": "https://x.fbcdn.net/two.jpg"},
            {"formats": [], "thumbnail": "https://evil.example/three.jpg"}]});
        let slides = read(&found);
        assert_eq!(slides.len(), 2);
        assert_eq!(
            slides[0].film.as_deref(),
            Some("https://x.cdninstagram.com/best.mp4")
        );
        assert_eq!(
            json!(slides),
            json!([{"video": true}, {"video": false}]),
            "no address leaves the app"
        );
    }

    #[test]
    fn a_video_without_sound_is_still_a_video() {
        let mut silent = film("1");
        silent["acodec"] = json!("none");
        assert!(read(&json!({"formats": [silent]}))[0].video);
    }

    #[test]
    fn fetches_only_from_instagram() {
        assert!(is_instagrams(FILM));
        for other in [
            "http://x.cdninstagram.com/a",
            "https://cdninstagram.com.evil.example/a",
            "https://evil.example/.cdninstagram.com",
            "https://evil.example#.cdninstagram.com",
            "https://user@evil.example:1/.fbcdn.net",
            "https://a@b.cdninstagram.com/",
            "file:///etc/passwd",
        ] {
            assert!(!is_instagrams(other), "{other}");
        }
    }

    #[test]
    fn looks_a_post_up_once_and_again_when_its_address_has_ended() {
        let (player, dir) = player("play-once", &json!({"formats": [film("1")]}), ALL);
        let look = || player.slides(&post("AAA"));
        assert_eq!(look().unwrap(), look().unwrap());
        assert_eq!(count(&dir, "looked"), 1);
        let args = std::fs::read_to_string(dir.join("looked")).unwrap();
        assert!(args.contains("--no-cookies-from-browser") && args.contains("--dump-single-json"));
        let soon = format!("https://x.cdninstagram.com/a.mp4?oe={:X}", now() + 60);
        let found = json!({"formats": [{"format_id": "1", "url": soon}]});
        std::fs::write(dir.join("found"), found.to_string()).unwrap();
        for _ in 0..2 {
            player.slides(&post("BBB")).unwrap();
        }
        assert_eq!(count(&dir, "looked"), 3, "one that ends soon is not kept");
        assert!(
            player
                .slides(&Post {
                    url: "https://evil.example/".into(),
                    ..post("CCC")
                })
                .is_err()
        );
        assert_eq!(count(&dir, "looked"), 3);
    }

    #[test]
    fn leaves_instagram_alone_after_a_refusal_but_not_after_a_private_post() {
        let (player, dir) = player("play-refused", &Value::Null, ALL);
        let look = |code: &str| player.slides(&post(code)).is_err();
        std::fs::write(dir.join("said"), "This content isn't available to everyone").unwrap();
        assert!(look("A") && look("B"));
        assert_eq!(count(&dir, "looked"), 2);
        assert!(look("A"));
        assert_eq!(
            count(&dir, "looked"),
            2,
            "it is not asked for again at once"
        );
        std::fs::write(
            dir.join("said"),
            "ERROR: You have exceeded the rate-limit for accessing posts anonymously",
        )
        .unwrap();
        assert!(look("C") && look("D"));
        assert_eq!(count(&dir, "looked"), 3);
    }

    #[test]
    fn passes_a_file_on_and_forbids_keeping_it() {
        let (player, _) = player("play-pass", &json!({"formats": [film("1")]}), ALL);
        let got = sent(&player, &wanted(None));
        assert!(
            got.starts_with("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: 26\r\n"),
            "{got}"
        );
        assert!(got.contains("Cache-Control: no-store\r\n"));
        assert!(got.ends_with("\r\n\r\nabcdefghijklmnopqrstuvwxyz"));
    }

    /// Gives the letters from the place that is asked for, but at most ten at a time.
    const SHORT: &str = r#"for A; do case "$A" in *[0-9]-*) FIRST=${A%%-*}; LAST=${A##*-};; esac; done
[ "${LAST:-99}" -gt 25 ] && LAST=25
printf 'HTTP/2 206\r\ncontent-type: video/mp4\r\ncontent-length: %s\r\ncontent-range: bytes %s-%s/26\r\n\r\n' $((${LAST:-25} - FIRST + 1)) $FIRST ${LAST:-25}
tail -c +$((FIRST + 1)) $DIR/letters | head -c 10"#;

    #[test]
    fn goes_on_where_instagram_closed_the_connection() {
        let (player, dir) = player("play-resume", &json!({"formats": [film("1")]}), SHORT);
        let got = sent(&player, &wanted(Some((2, None))));
        assert!(got.starts_with("HTTP/1.1 206 Partial Content"), "{got}");
        assert!(
            got.contains("Content-Range: bytes 2-25/26\r\n")
                && got.contains("Content-Length: 24\r\n")
        );
        assert!(got.ends_with("\r\n\r\ncdefghijklmnopqrstuvwxyz"), "{got}");
        assert_eq!(count(&dir, "fetched"), 3);
        let asked = std::fs::read_to_string(dir.join("fetched")).unwrap();
        assert!(
            asked.contains(&format!("--range 2-{} ", 1 + PIECE)),
            "{asked}"
        );
        let some = sent(&player, &wanted(Some((3, Some(5)))));
        assert!(some.ends_with("\r\n\r\ndef"), "{some}");
    }

    #[test]
    fn waits_for_a_network_that_comes_back_but_not_forever() {
        let found = json!({"formats": [film("1")]});
        let away = SHORT
            .replace("tail -c", "[ $N -gt 1 ] && [ $N -lt 5 ] && exit\ntail -c")
            .replace("printf 'HTTP", "[ $N -eq 6 ] && exit\nprintf 'HTTP");
        let (back, dir) = player("play-back", &found, &away);
        assert!(
            sent(&back, &wanted(Some((0, None)))).ends_with("\r\n\r\nabcdefghijklmnopqrstuvwxyz")
        );
        assert_eq!(count(&dir, "fetched"), 7);
        let (never, dir) = player(
            "play-never",
            &found,
            &SHORT.replace("printf 'HTTP", "[ $N -gt 1 ] && exit\nprintf 'HTTP"),
        );
        assert!(sent(&never, &wanted(Some((0, None)))).ends_with("\r\n\r\nabcdefghij"));
        assert_eq!(count(&dir, "fetched"), 1 + TRIES as usize);
    }

    /// Waits until a player has nothing left to get ready.
    fn settle(player: &Player) {
        while player.state().workers > 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_post_that_was_got_ready_plays_from_memory() {
        let found = json!({"formats": [film("1")]});
        let (player, dir) = player("play-ready", &found, SHORT);
        player.prepare(vec![post("AAA"), post("AAA")]);
        settle(&player);
        assert_eq!((count(&dir, "looked"), count(&dir, "fetched")), (1, 1));
        let got = sent(&player, &wanted(Some((0, None))));
        assert!(got.contains("Content-Range: bytes 0-9/26\r\n"), "{got}");
        assert!(got.ends_with("\r\n\r\nabcdefghij"));
        assert!(sent(&player, &wanted(Some((2, Some(4))))).ends_with("\r\n\r\ncde"));
        assert_eq!(count(&dir, "fetched"), 1, "Instagram was not asked again");
        let next = sent(&player, &wanted(Some((10, None))));
        assert!(next.contains("Content-Range: bytes 10-25/26\r\n"), "{next}");
        let whole = sent(&player, &wanted(None));
        assert!(whole.starts_with("HTTP/1.1 200") && whole.contains("Content-Length: 26\r\n"));
        assert!(
            whole.ends_with("\r\n\r\nabcdefghijklmnopqrstuvwxyz"),
            "{whole}"
        );
    }

    #[test]
    fn gets_ready_what_is_wanted_now_and_asks_once_for_each_post() {
        let (player, dir) = player("play-queue", &json!({"formats": [film("1")]}), SHORT);
        let slow = script(
            &dir,
            "lookup-slow",
            "echo \"$@\" >> $DIR/looked; sleep 0.3; cat $DIR/found",
        );
        let player = Player {
            lookup: slow,
            ..player
        };
        player.prepare(["A", "B", "C", "D", "E"].map(post).into());
        std::thread::sleep(Duration::from_millis(100));
        player.prepare(vec![post("F")]);
        assert!(
            player.slides(&post("A")).is_ok(),
            "waits for the lookup that runs"
        );
        settle(&player);
        let looked = std::fs::read_to_string(dir.join("looked")).unwrap();
        let mut codes: Vec<_> = looked
            .lines()
            .map(|l| l.rsplit('/').nth(1).unwrap())
            .collect();
        codes.sort_unstable();
        assert_eq!(codes, ["A", "B", "C", "F"]);
    }

    #[test]
    fn looks_up_a_new_address_once_when_the_old_one_is_refused() {
        let refused = format!(
            "[ $N -eq 1 ] && {{ printf 'HTTP/2 403\\r\\ncontent-length: 0\\r\\n\\r\\n'; exit; }}\n{ALL}"
        );
        let (one, dir) = player("play-expired", &json!({"formats": [film("1")]}), &refused);
        assert!(sent(&one, &wanted(None)).starts_with("HTTP/1.1 200"));
        assert_eq!(count(&dir, "looked"), 2);
        let (never, dir) = player("play-gone", &json!({"formats": [film("1")]}), "true");
        assert!(sent(&never, &wanted(None)).starts_with("HTTP/1.1 502"));
        assert_eq!(count(&dir, "looked"), 2);
        let missing = Wanted {
            slide: 7,
            ..wanted(None)
        };
        assert!(sent(&never, &missing).starts_with("HTTP/1.1 502"));
    }

    #[test]
    fn a_picture_has_to_be_a_picture() {
        let found = json!({"formats": [], "thumbnail": "https://x.cdninstagram.com/a.jpg"});
        let wanted = Wanted {
            part: Part::Picture,
            ..wanted(None)
        };
        let page = ALL.replace("video/mp4", "text/html");
        assert!(sent(&player("play-page", &found, &page).0, &wanted).starts_with("HTTP/1.1 502"));
        let picture = ALL.replace("video/mp4", "image/webp");
        let got = sent(&player("play-picture", &found, &picture).0, &wanted);
        assert!(got.contains("Content-Type: image/webp\r\n"), "{got}");
    }

    #[test]
    fn reads_the_range_a_browser_asks_for() {
        assert_eq!(range("bytes=0-"), Some((0, None)));
        assert_eq!(range("bytes=5-9"), Some((5, Some(9))));
        for other in [
            "bytes=9-5",
            "bytes=-5",
            "bytes=1-2,4-5",
            "bytes=0-0; rm",
            "lines=1-2",
            "",
        ] {
            assert_eq!(range(other), None, "{other}");
        }
    }
}
