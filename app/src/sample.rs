//! A made-up export folder, for tests and for trying the app. Nothing here is real.

use crate::Result;
use serde_json::{Value, json};
use std::path::Path;

const PICTURES: [&[u8]; 3] = [
    include_bytes!("../assets/sample/a.jpg"),
    include_bytes!("../assets/sample/b.jpg"),
    include_bytes!("../assets/sample/c.jpg"),
];

/// Creator, media type, caption, hashtag.
const POSTS: [(&str, u8, &str, &str); 12] = [
    (
        "crumb.and.co",
        1,
        "15 minute miso noodles. Comment NOODLES for the sauce.",
        "weeknight",
    ),
    ("trailnotes", 1, "Dawn hike above the clouds", "hiking"),
    ("devsnacks", 2, "Git commands you forget", "git"),
    (
        "greenshelf",
        2,
        "Repotting a monstera without the mess",
        "plants",
    ),
    (
        "pasta.lab",
        8,
        "Cacio e pepe emulsion, step by step",
        "pasta",
    ),
    ("saltline", 2, "Clean morning swell", "surfing"),
    ("vinyl.room", 1, "Late night ambient setup", "music"),
    ("nordic.nest", 8, "Oak shelving in the study", "interiors"),
    ("ferment.club", 2, "Quick pickled red onions", "pickles"),
    (
        "shellhabits",
        1,
        "Five terminal aliases worth stealing",
        "terminal",
    ),
    ("slowtravel.pm", 1, "Three quiet towns by train", "trains"),
    ("benchwork", 2, "Sharpening a chisel by hand", "woodwork"),
];

const FOLDERS: [(&str, &[usize]); 3] =
    [("Food", &[0, 4, 8]), ("Travel", &[1, 5]), ("Code", &[2, 0])];

fn code(i: usize) -> String {
    format!("SAMPLE{i:02}")
}

fn entry(i: usize) -> Value {
    let (creator, kind, caption, tag) = POSTS[i];
    let path = if kind == 2 { "reel" } else { "p" };
    let url = format!("https://www.instagram.com/{path}/{}/", code(i));
    let group =
        |label: &str, value: &str| json!({"title": "", "dict": [{"label": label, "value": value}]});
    json!({"timestamp": 1_790_000_000 - i as i64 * 86_400, "media": [], "label_values": [
        {"label": "URL", "value": url, "href": url},
        {"label": "Caption", "value": format!("{caption} #{tag}")},
        {"title": "Hashtags", "dict": [group("Name", tag)]},
        {"title": "Owner", "dict": [group("Username", creator)]},
    ]})
}

/// Writes to a folder that must not exist yet, so real exports are never overwritten.
pub fn write(dir: &Path) -> Result<()> {
    if dir.exists() {
        return Err(format!("{} already exists", dir.display()).into());
    }
    std::fs::create_dir_all(dir.join("folders"))?;
    std::fs::create_dir_all(dir.join("media"))?;
    let all: Vec<Value> = (0..POSTS.len()).map(entry).collect();
    std::fs::write(
        dir.join("saved_posts.json"),
        serde_json::to_string_pretty(&all)?,
    )?;
    for (name, members) in FOLDERS {
        let posts: Vec<Value> = members.iter().map(|&i| entry(i)).collect();
        std::fs::write(
            dir.join(format!("folders/{name}.json")),
            serde_json::to_string_pretty(&posts)?,
        )?;
    }
    let metadata: String = (0..POSTS.len())
        .map(|i| {
            let kind = POSTS[i].1;
            let duration = if kind == 2 { 30 + i * 7 } else { 0 };
            let row = json!({"shortcode": code(i), "saved_at_exact": i < 9,
                "media": {"media_type": kind, "video_duration": duration}});
            format!("{row}\n")
        })
        .collect();
    std::fs::write(dir.join("metadata.jsonl"), metadata)?;
    let comments = json!({"shortcode": code(0), "comments": [
        {"username": "hungry.reader", "text": "Made this tonight, lovely.", "likes": 12, "created_at": 1_790_000_100},
        {"username": "crumb.and.co", "text": "Sauce: miso, sesame oil, garlic.", "likes": 40, "created_at": 1_790_000_200},
    ]});
    std::fs::write(dir.join("comments.jsonl"), format!("{comments}\n"))?;
    for i in 0..9 {
        std::fs::write(
            dir.join(format!("media/{}.jpg", code(i))),
            PICTURES[i % PICTURES.len()],
        )?;
    }
    Ok(())
}
