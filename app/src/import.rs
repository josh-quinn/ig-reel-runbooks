//! The only module that knows the export folder's layout.

use crate::{Result, db::Db};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, PartialEq)]
pub struct Done {
    pub read: usize,
    pub new: usize,
    /// Posts put into a folder.
    pub placed: usize,
    /// Entries of a collection without a link to a post.
    pub skipped: usize,
}

struct Entry {
    shortcode: String,
    url: String,
    kind: &'static str,
    creator: String,
    caption: String,
    hashtags: String,
    saved_at: i64,
    saved_exact: bool,
    duration: f64,
}

pub fn run(db: &mut Db, dir: &Path) -> Result<Done> {
    bring_in(db, dir, |_, _| Ok(()))
}

/// Imports what an update read from Instagram, and records the update and Instagram's counts with it.
pub fn update(db: &mut Db, dir: &Path, full: bool, started_at: i64) -> Result<Done> {
    let listed = read_json(&dir.join("collections.json"))?;
    bring_in(db, dir, |tx, done| {
        for row in listed.as_array().into_iter().flatten() {
            for (id, count) in row["counts"].as_object().into_iter().flatten() {
                tx.execute(
                    "INSERT OR REPLACE INTO collection_counts VALUES (?, ?)",
                    params![id, count.as_i64()],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO updates (full, started_at, finished_at, new_posts, placed) VALUES (?, ?, unixepoch(), ?, ?)",
            params![full, started_at, done.new as i64, done.placed as i64],
        )?;
        Ok(())
    })
}

fn bring_in(
    db: &mut Db,
    dir: &Path,
    record: impl FnOnce(&Transaction, &Done) -> Result<()>,
) -> Result<Done> {
    let posts = read_json(&dir.join("saved_posts.json"))?;
    let posts = posts
        .as_array()
        .ok_or("saved_posts.json is not a list of posts")?;
    let metadata = read_lines(&dir.join("metadata.jsonl"))?;
    let comments = read_lines(&dir.join("comments.jsonl"))?;
    let collections = read_collections(dir)?;
    let mut done = Done {
        read: 0,
        new: 0,
        placed: 0,
        skipped: 0,
    };
    let pictures = db.pictures.clone();
    let tx = db.conn.transaction()?;
    let mut ids = HashMap::new();
    let take = |entry: &Entry| -> Result<(i64, bool)> {
        let (id, new) = upsert(&tx, entry)?;
        let picture = format!("{}.jpg", entry.shortcode);
        let source = dir.join("media").join(&picture);
        if source.is_file() {
            std::fs::copy(source, pictures.join(&picture))?;
            tx.execute("UPDATE posts SET has_picture = 1 WHERE id = ?", [id])?;
        }
        if let Some(row) = comments.get(&entry.shortcode) {
            replace_comments(&tx, id, row)?;
        }
        Ok((id, new))
    };
    for post in posts {
        let Some(entry) = entry(post, &metadata) else {
            continue;
        };
        let (id, new) = take(&entry)?;
        done.read += 1;
        done.new += usize::from(new);
        ids.insert(entry.shortcode, id);
    }
    // Instagram leaves some posts out of the saved list although a collection still holds them.
    for post in collections.iter().flat_map(|c| &c.posts) {
        let Some(mut entry) = entry(post, &metadata) else {
            done.skipped += 1;
            continue;
        };
        if ids.contains_key(&entry.shortcode) {
            continue;
        }
        let sql = "SELECT id FROM posts WHERE shortcode = ?";
        let held = tx
            .query_row(sql, [&entry.shortcode], |r| r.get(0))
            .optional()?;
        let id = match held {
            Some(id) => id,
            None => {
                entry.saved_exact = false;
                done.read += 1;
                done.new += 1;
                take(&entry)?.0
            }
        };
        ids.insert(entry.shortcode, id);
    }
    let (seen, placed) = place(&tx, &collections, &ids)?;
    done.placed = placed;
    if done.new + seen > 0 {
        // An older snapshot would drop the placements just imported.
        tx.execute("DELETE FROM undo", [])?;
    }
    record(&tx, &done)?;
    tx.commit()?;
    Ok(done)
}

fn read_json(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// A JSON-lines file keyed by shortcode. An absent file is empty.
fn read_lines(path: &Path) -> Result<HashMap<String, Value>> {
    if !path.exists() {
        return Ok(HashMap::new());
    }
    let mut rows = HashMap::new();
    for (number, line) in std::fs::read_to_string(path)?.lines().enumerate() {
        let row: Value = serde_json::from_str(line)
            .map_err(|e| format!("{} line {}: {e}", path.display(), number + 1))?;
        if let Some(code) = row["shortcode"].as_str() {
            rows.insert(code.to_string(), row);
        }
    }
    Ok(rows)
}

/// One Instagram collection, or several of the same name.
struct Collection {
    name: String,
    /// Instagram's ids, when the export has them.
    ids: Vec<String>,
    file: String,
    shortcodes: Vec<String>,
    /// The entries of its file, as Instagram wrote them.
    posts: Vec<Value>,
}

/// `collections.json` lists the collections with their ids and files. Without it each file in `folders` is one, named
/// after the file.
fn read_collections(dir: &Path) -> Result<Vec<Collection>> {
    let (list, folders) = (dir.join("collections.json"), dir.join("folders"));
    let mut found = Vec::new();
    if list.exists() {
        for row in read_json(&list)?.as_array().into_iter().flatten() {
            let text = |key: &str| row[key].as_str().unwrap_or_default().trim().to_string();
            let ids = row["ids"].as_array().into_iter().flatten();
            found.push(Collection {
                name: text("name"),
                ids: ids.filter_map(|i| i.as_str()).map(String::from).collect(),
                file: text("file"),
                shortcodes: Vec::new(),
                posts: Vec::new(),
            });
        }
    } else if folders.is_dir() {
        for file in std::fs::read_dir(&folders)? {
            let path = file?.path();
            if path.extension().is_some_and(|e| e == "json") {
                let part = |s: Option<&std::ffi::OsStr>| {
                    s.unwrap_or_default().to_string_lossy().trim().to_string()
                };
                found.push(Collection {
                    name: part(path.file_stem()),
                    ids: Vec::new(),
                    file: part(path.file_name()),
                    shortcodes: Vec::new(),
                    posts: Vec::new(),
                });
            }
        }
        // The order of a directory is random; new folders should not be.
        found.sort_by(|a, b| a.name.cmp(&b.name));
    }
    if found.is_empty() {
        return official_collections(dir);
    }
    for collection in &mut found {
        // Only a file directly inside `folders`.
        let name = Path::new(&collection.file)
            .file_name()
            .ok_or("collections.json names no file")?;
        collection.posts = match read_json(&folders.join(name))? {
            Value::Array(posts) => posts,
            _ => Vec::new(),
        };
        let urls = collection.posts.iter().map(|post| label(post, "URL"));
        collection.shortcodes = urls.filter_map(shortcode).collect();
    }
    Ok(found)
}

/// Instagram's own download keeps every collection in one file. Its entries have no date of their own, so each takes
/// the collection's.
fn official_collections(dir: &Path) -> Result<Vec<Collection>> {
    let file = dir.join("saved_collections.json");
    if !file.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for row in read_json(&file)?.as_array().into_iter().flatten() {
        let name = decode(label(row, "Name")).trim().to_string();
        let values = row["label_values"].as_array().into_iter().flatten();
        let posts: Vec<Value> = values
            .filter(|v| v["title"] == "Media")
            .flat_map(|v| v["dict"].as_array().into_iter().flatten())
            .map(|media| json!({"timestamp": row["timestamp"], "label_values": media["dict"]}))
            .collect();
        if name.is_empty() {
            continue;
        }
        let urls = posts.iter().map(|post| label(post, "URL"));
        found.push(Collection {
            name,
            ids: Vec::new(),
            file: String::new(),
            shortcodes: urls.filter_map(shortcode).collect(),
            posts,
        });
    }
    Ok(found)
}

fn label<'a>(post: &'a Value, name: &str) -> &'a str {
    let values = post["label_values"].as_array().into_iter().flatten();
    values
        .into_iter()
        .find(|v| v["label"] == name)
        .and_then(|v| v["value"].as_str())
        .unwrap_or_default()
}

/// The values of one label across every group of a titled section.
fn section<'a>(post: &'a Value, title: &str, name: &'a str) -> impl Iterator<Item = &'a str> {
    post["label_values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |v| v["title"] == title)
        .flat_map(|v| v["dict"].as_array().into_iter().flatten())
        .flat_map(|group| group["dict"].as_array().into_iter().flatten())
        .filter(move |v| v["label"] == name)
        .filter_map(|v| v["value"].as_str())
}

/// The last path segment of a post URL, restricted to characters that are safe in a file name.
fn shortcode(url: &str) -> Option<String> {
    let code = url.trim_end_matches('/').rsplit('/').next()?;
    let safe = code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (!code.is_empty() && safe && url.starts_with("https://www.instagram.com/"))
        .then(|| code.to_string())
}

/// Instagram's own export stores UTF-8 bytes as one character each. Undo that where it is certain.
fn decode(text: &str) -> String {
    let bytes: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(c).ok()).collect();
    bytes
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_else(|| text.to_string())
}

fn entry(post: &Value, metadata: &HashMap<String, Value>) -> Option<Entry> {
    let url = label(post, "URL").to_string();
    let shortcode = shortcode(&url)?;
    let extra = metadata.get(&shortcode);
    let media = extra.map(|row| &row["media"]);
    let kind = match media.and_then(|m| m["media_type"].as_i64()) {
        Some(2) => "video",
        Some(8) => "carousel",
        Some(_) => "photo",
        None if url.contains("/reel/") => "video",
        None => "photo",
    };
    let hashtags: Vec<String> = section(post, "Hashtags", "Name").map(decode).collect();
    Some(Entry {
        kind,
        creator: section(post, "Owner", "Username")
            .next()
            .unwrap_or_default()
            .to_string(),
        caption: decode(label(post, "Caption")),
        hashtags: hashtags.join(" "),
        saved_at: post["timestamp"].as_i64().unwrap_or(0),
        saved_exact: extra
            .and_then(|row| row["saved_at_exact"].as_bool())
            .unwrap_or(true),
        duration: media
            .and_then(|m| m["video_duration"].as_f64())
            .unwrap_or(0.0),
        shortcode,
        url,
    })
}

/// An estimated saved date never replaces the date that is there.
fn upsert(tx: &Transaction, e: &Entry) -> Result<(i64, bool)> {
    let new = !tx
        .prepare("SELECT 1 FROM posts WHERE shortcode = ?")?
        .exists([&e.shortcode])?;
    let id: i64 = tx.query_row(
        "INSERT INTO posts (shortcode, url, kind, creator, caption, hashtags, saved_at, saved_exact, duration)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (shortcode) DO UPDATE SET url = ?2, kind = ?3, creator = ?4, caption = ?5, hashtags = ?6,
           saved_at = iif(?8, ?7, saved_at), saved_exact = max(saved_exact, ?8), duration = ?9
         RETURNING id",
        params![e.shortcode, e.url, e.kind, e.creator, e.caption, e.hashtags, e.saved_at, e.saved_exact, e.duration],
        |r| r.get(0),
    )?;
    tx.execute("DELETE FROM posts_fts WHERE rowid = ?", [id])?;
    tx.execute(
        "INSERT INTO posts_fts (rowid, caption, creator, hashtags) VALUES (?, ?, ?, ?)",
        params![id, e.caption, e.creator, e.hashtags],
    )?;
    Ok((id, new))
}

fn replace_comments(tx: &Transaction, id: i64, row: &Value) -> Result<()> {
    tx.execute("DELETE FROM comments WHERE post_id = ?", [id])?;
    for c in row["comments"].as_array().into_iter().flatten() {
        tx.execute(
            "INSERT INTO comments VALUES (?, ?, ?, ?, ?)",
            params![
                id,
                c["username"].as_str().unwrap_or_default(),
                c["text"].as_str().unwrap_or_default(),
                c["likes"].as_i64().unwrap_or(0),
                c["created_at"].as_i64().unwrap_or(0)
            ],
        )?;
    }
    Ok(())
}

/// Adds each post to the folder that its collection feeds, only the first time that placement is ever seen.
/// How many entries of collections were not known before, and how many of them went into a folder.
fn place(
    tx: &Transaction,
    collections: &[Collection],
    posts: &HashMap<String, i64>,
) -> Result<(usize, usize)> {
    let (mut seen, mut placed) = (0, 0);
    let links = links(tx, collections)?;
    for (collection, link) in collections.iter().zip(links) {
        let inside: Vec<i64> = collection
            .shortcodes
            .iter()
            .filter_map(|c| posts.get(c).copied())
            .collect();
        let link = match link {
            Some(link) => link,
            None if inside.is_empty() => continue,
            None => new_link(tx, collection)?,
        };
        for post in inside {
            let first =
                tx.execute("INSERT OR IGNORE INTO imported VALUES (?, ?)", [post, link])? == 1;
            if first {
                seen += 1;
                placed += tx.execute(
                    "INSERT OR IGNORE INTO membership SELECT ?, group_id, 'import' FROM folders
                     WHERE id = ? AND group_id IS NOT NULL",
                    [post, link],
                )?;
            }
        }
    }
    Ok((seen, placed))
}

/// The known link of each collection: by Instagram's id, and by name only where no id says otherwise. All of them are
/// matched before any is written, because two collections can have swapped names.
fn links(tx: &Transaction, collections: &[Collection]) -> Result<Vec<Option<i64>>> {
    let mut statement =
        tx.prepare("SELECT id, name, source_id FROM folders WHERE section = 'posts' ORDER BY id")?;
    let known: Vec<(i64, String, Option<String>)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let listed: Vec<&String> = collections.iter().flat_map(|c| &c.ids).collect();
    let mut found = Vec::new();
    for collection in collections {
        let stem = collection.file.trim_end_matches(".json");
        let by_id = known
            .iter()
            .find(|(_, _, id)| id.as_ref().is_some_and(|id| collection.ids.contains(id)));
        let by_name = || {
            known.iter().find(|(_, name, id)| {
                (*name == collection.name || name == stem)
                    && id.as_ref().is_none_or(|id| !listed.contains(&id))
            })
        };
        found.push(by_id.or_else(by_name).map(|(link, ..)| *link));
    }
    for (collection, link) in collections.iter().zip(&found) {
        tx.execute(
            "UPDATE folders SET name = ?, source_id = coalesce(?, source_id) WHERE id = ?",
            params![collection.name, collection.ids.first(), link],
        )?;
    }
    Ok(found)
}

/// A new collection feeds the top level folder of its name, which is made if needed.
fn new_link(tx: &Transaction, collection: &Collection) -> Result<i64> {
    tx.execute(
        "INSERT OR IGNORE INTO groups (name) VALUES (?)",
        [&collection.name],
    )?;
    tx.execute(
        "INSERT INTO folders (name, source_id, group_id) SELECT name, ?, id FROM groups
         WHERE name = ? AND parent_id IS NULL AND section = 'posts'",
        params![collection.ids.first(), collection.name],
    )?;
    Ok(tx.last_insert_rowid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Section;
    use crate::{db::Filter, sample, test_dir};

    fn library(name: &str) -> (Db, std::path::PathBuf) {
        let dir = test_dir(name);
        sample::write(&dir.join("export")).unwrap();
        (
            Db::open(&dir.join("data/app.db"), &dir.join("data")).unwrap(),
            dir.join("export"),
        )
    }

    fn group(db: &Db, name: &str) -> i64 {
        db.groups(Section::Posts)
            .unwrap()
            .iter()
            .find(|g| g.name == name)
            .unwrap()
            .id
    }

    fn count(db: &Db, filter: Filter) -> usize {
        db.posts(&filter).unwrap().len()
    }

    #[test]
    fn imports_the_sample_with_everything() {
        let (mut db, export) = library("full");
        let done = run(&mut db, &export).unwrap();
        assert_eq!((done.read, done.new), (12, 12));
        let posts = db.posts(&Filter::default()).unwrap();
        assert_eq!(posts[0].creator, "crumb.and.co");
        assert_eq!(posts.iter().filter(|p| p.has_picture).count(), 9);
        assert!(posts.iter().any(|p| p.kind == "carousel"));
        assert!(posts.iter().any(|p| !p.saved_exact));
        assert_eq!(db.comments(posts[0].id).unwrap().len(), 2);
        assert_eq!(db.groups(Section::Posts).unwrap().len(), 3);
    }

    #[test]
    fn the_post_list_alone_is_enough() {
        let (mut db, export) = library("list-only");
        for extra in ["folders", "media"] {
            std::fs::remove_dir_all(export.join(extra)).unwrap();
        }
        for extra in ["metadata.jsonl", "comments.jsonl"] {
            std::fs::remove_file(export.join(extra)).unwrap();
        }
        assert_eq!(run(&mut db, &export).unwrap().new, 12);
        assert!(db.groups(Section::Posts).unwrap().is_empty());
        assert_eq!(
            count(
                &db,
                Filter {
                    group: Some(None),
                    ..Filter::default()
                }
            ),
            12
        );
    }

    #[test]
    fn a_second_import_keeps_the_owners_edits() {
        let (mut db, export) = library("again");
        run(&mut db, &export).unwrap();
        let (food, code) = (group(&db, "Food"), group(&db, "Code"));
        let moved = db
            .posts(&Filter {
                group: Some(Some(food)),
                ..Filter::default()
            })
            .unwrap()[0]
            .id;
        db.place(&[moved], &[code], &[], true).unwrap();
        db.rename_group(food, "Cooking").unwrap();
        db.delete_group(group(&db, "Travel")).unwrap();
        assert_eq!(run(&mut db, &export).unwrap().new, 0);
        let names: Vec<String> = db
            .groups(Section::Posts)
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names, ["Code", "Cooking"]);
        let post = db
            .posts(&Filter::default())
            .unwrap()
            .into_iter()
            .find(|p| p.id == moved)
            .unwrap();
        assert_eq!(post.groups, [code]);
    }

    #[test]
    fn an_import_follows_a_folder_that_was_renamed_and_moved() {
        let (mut db, export) = library("follow");
        // The first export is older: two of the Food posts are not in it yet.
        let file = export.join("folders/Food.json");
        let full = std::fs::read_to_string(&file).unwrap();
        let mut older: Vec<Value> = serde_json::from_str(&full).unwrap();
        let food_posts = older.len();
        older.truncate(food_posts - 2);
        std::fs::write(&file, serde_json::to_string(&older).unwrap()).unwrap();
        run(&mut db, &export).unwrap();
        let food = group(&db, "Food");
        db.rename_group(food, "Recipes").unwrap();
        let making = db.create_group("Making", None, Section::Posts).unwrap();
        db.move_group(food, Some(making)).unwrap();
        std::fs::write(&file, full).unwrap();
        run(&mut db, &export).unwrap();
        let groups = db.groups(Section::Posts).unwrap();
        assert!(groups.iter().all(|g| g.name != "Food"));
        let recipes = groups
            .iter()
            .find(|g| g.path == "Making / Recipes")
            .unwrap();
        assert_eq!(recipes.count as usize, food_posts);
    }

    #[test]
    fn collection_ids_survive_a_rename_on_instagram() {
        let (mut db, export) = library("ids");
        let list = |rows: Value| {
            std::fs::write(export.join("collections.json"), rows.to_string()).unwrap();
        };
        // The first import has no ids, the second one learns them.
        run(&mut db, &export).unwrap();
        let (food, code) = (group(&db, "Food"), group(&db, "Code"));
        list(
            json!([{"name": "Food", "ids": ["1"], "file": "Food.json"}, {"name": "Code", "ids": ["2"], "file": "Code.json"}]),
        );
        run(&mut db, &export).unwrap();
        // Food is now called Code, Code is called A/B, and the file of the old name is still there.
        let folders = export.join("folders");
        std::fs::rename(folders.join("Code.json"), folders.join("A_B.json")).unwrap();
        std::fs::copy(folders.join("Food.json"), folders.join("Code.json")).unwrap();
        std::fs::copy(folders.join("Travel.json"), folders.join("New.json")).unwrap();
        list(
            json!([{"name": "Code", "ids": ["1"], "file": "Code.json"}, {"name": "A/B", "ids": ["2"], "file": "A_B.json"}, {"name": "New", "ids": ["3"], "file": "New.json"}]),
        );
        let before = [food, code].map(|g| {
            db.groups(Section::Posts)
                .unwrap()
                .iter()
                .find(|x| x.id == g)
                .unwrap()
                .count
        });
        run(&mut db, &export).unwrap();
        let groups = db.groups(Section::Posts).unwrap();
        assert_eq!(
            [food, code].map(|g| groups.iter().find(|x| x.id == g).unwrap().count),
            before
        );
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Code", "Food", "New", "Travel"]);
    }

    #[test]
    fn merging_keeps_every_post() {
        let (mut db, export) = library("merge");
        run(&mut db, &export).unwrap();
        let (food, travel) = (group(&db, "Food"), group(&db, "Travel"));
        db.merge_groups(travel, food).unwrap();
        run(&mut db, &export).unwrap();
        assert_eq!(db.groups(Section::Posts).unwrap().len(), 2);
        assert_eq!(count(&db, Filter::default()), 12);
        assert_eq!(
            count(
                &db,
                Filter {
                    group: Some(Some(food)),
                    ..Filter::default()
                }
            ),
            5
        );
    }

    #[test]
    fn undo_takes_back_each_edit_in_turn() {
        let (mut db, export) = library("undo");
        run(&mut db, &export).unwrap();
        let (food, travel) = (group(&db, "Food"), group(&db, "Travel"));
        let state = |db: &Db| {
            let groups: Vec<_> = db
                .groups(Section::Posts)
                .unwrap()
                .into_iter()
                .map(|g| (g.id, g.name, g.count))
                .collect();
            let posts: Vec<_> = db
                .posts(&Filter::default())
                .unwrap()
                .into_iter()
                .map(|p| p.groups)
                .collect();
            (groups, posts)
        };
        let start = state(&db);
        db.place(&[1, 2, 3], &[travel], &[], true).unwrap();
        let moved = state(&db);
        db.merge_groups(travel, food).unwrap();
        db.delete_group(food).unwrap();
        assert!(db.rename_group(group(&db, "Code"), " ").is_err());
        db.undo().unwrap();
        db.undo().unwrap();
        assert_eq!(state(&db), moved);
        assert_eq!(db.undo().unwrap(), "Moved 3 posts");
        assert_eq!(state(&db), start);
        assert!(db.undo().is_err());
        run(&mut db, &export).unwrap();
        assert_eq!(state(&db), start);
    }

    #[test]
    fn searches_and_filters() {
        let (mut db, export) = library("search");
        run(&mut db, &export).unwrap();
        let text = |text| {
            count(
                &db,
                Filter {
                    text,
                    ..Filter::default()
                },
            )
        };
        assert_eq!(text("miso nood"), 1);
        assert_eq!(text("devsnacks"), 1);
        assert_eq!(text("weeknight"), 1);
        assert_eq!(text("\"unbalanced OR ("), 0);
        assert_eq!(
            count(
                &db,
                Filter {
                    kind: "carousel",
                    ..Filter::default()
                }
            ),
            2
        );
        assert_eq!(
            count(
                &db,
                Filter {
                    group: Some(None),
                    ..Filter::default()
                }
            ),
            6
        );
    }

    #[test]
    fn repairs_the_exports_double_encoding_and_refuses_odd_urls() {
        assert_eq!(decode("caf\u{c3}\u{a9}"), "caf\u{e9}");
        assert_eq!(decode("caf\u{e9}"), "caf\u{e9}");
        assert_eq!(
            shortcode("https://www.instagram.com/p/../../etc"),
            Some("etc".into())
        );
        assert_eq!(shortcode("https://www.instagram.com/p/.."), None);
        assert_eq!(shortcode("javascript:alert(1)"), None);
    }

    /// An export folder as an update writes it: only what was read, but every collection with Instagram's count.
    fn news(
        dir: &Path,
        posts: &[(&str, i64, bool)],
        collections: &[(&str, &str, i64, &[&str])],
    ) -> std::path::PathBuf {
        let dir = dir.with_file_name("news");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folders")).unwrap();
        let entry = |code: &str, at: i64| {
            json!({"timestamp": at, "label_values": [
                {"label": "URL", "value": format!("https://www.instagram.com/p/{code}/")}]})
        };
        let list: Vec<Value> = posts.iter().map(|(code, at, _)| entry(code, *at)).collect();
        let write =
            |name: &str, value: &Value| std::fs::write(dir.join(name), value.to_string()).unwrap();
        write("saved_posts.json", &list.into());
        let lines: Vec<String> = posts
            .iter()
            .map(|(code, _, exact)| {
                json!({"shortcode": code, "saved_at_exact": exact, "media": {}}).to_string()
            })
            .collect();
        std::fs::write(dir.join("metadata.jsonl"), lines.join("\n")).unwrap();
        let mut listed = Vec::new();
        for (id, name, count, codes) in collections {
            let inside: Vec<Value> = codes.iter().map(|code| entry(code, 1)).collect();
            write(&format!("folders/{name}.json"), &inside.into());
            listed.push(json!({"name": name, "ids": [id], "file": format!("{name}.json"), "counts": {*id: count}}));
        }
        write("collections.json", &listed.into());
        dir
    }

    fn saved(db: &Db, code: &str) -> (i64, bool) {
        let sql = "SELECT saved_at, saved_exact FROM posts WHERE shortcode = ?";
        db.conn
            .query_row(sql, [code], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
    }

    #[test]
    fn reads_the_collections_of_instagrams_own_download() {
        let dir = test_dir("official");
        let mut db = Db::open(&dir.join("data/app.db"), &dir.join("data")).unwrap();
        let url = |code: &str| json!({"label": "URL", "value": format!("https://www.instagram.com/p/{code}/")});
        let listed = json!([{"timestamp": 100, "label_values": [url("AAA")]}]);
        let collections = json!([{"timestamp": 50, "label_values": [
            {"label": "Name", "value": "Art"},
            {"title": "Media", "dict": [{"dict": [url("AAA")]}, {"dict": [url("BBB")]}]}]}]);
        std::fs::write(dir.join("saved_posts.json"), listed.to_string()).unwrap();
        std::fs::write(dir.join("saved_collections.json"), collections.to_string()).unwrap();

        let done = run(&mut db, &dir).unwrap();
        assert_eq!((done.new, done.placed), (2, 2));
        assert_eq!(
            count(
                &db,
                Filter {
                    group: Some(Some(group(&db, "Art"))),
                    ..Filter::default()
                }
            ),
            2
        );
        assert_eq!(saved(&db, "AAA"), (100, true));
        assert_eq!(saved(&db, "BBB"), (50, false));
        let done = run(&mut db, &dir).unwrap();
        assert_eq!((done.new, done.placed), (0, 0));
    }

    #[test]
    fn takes_posts_that_only_a_collection_lists() {
        let (mut db, export) = library("listed-only");
        let dir = news(
            &export,
            &[("AAA", 100, true)],
            &[("1", "Odd", 2, &["AAA", "BBB"])],
        );
        let file = dir.join("folders/Odd.json");
        let mut inside: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        inside.push(json!({"timestamp": 1, "label_values": []}));
        std::fs::write(&file, Value::from(inside).to_string()).unwrap();

        let done = run(&mut db, &dir).unwrap();
        assert_eq!(
            (done.read, done.new, done.placed, done.skipped),
            (2, 2, 2, 1)
        );
        assert_eq!(saved(&db, "AAA"), (100, true));
        assert_eq!(saved(&db, "BBB"), (1, false));
        let done = run(&mut db, &dir).unwrap();
        assert_eq!((done.new, done.placed), (0, 0));
    }

    #[test]
    fn an_estimated_date_never_replaces_a_date() {
        let (mut db, export) = library("dates");
        run(&mut db, &export).unwrap();
        let (exact, estimated) = (saved(&db, "SAMPLE00"), saved(&db, "SAMPLE11"));
        assert!(exact.1 && !estimated.1);
        let read = [("SAMPLE00", 5, false), ("SAMPLE11", 5, false)];
        run(&mut db, &news(&export, &read, &[])).unwrap();
        assert_eq!(saved(&db, "SAMPLE00"), exact);
        assert_eq!(saved(&db, "SAMPLE11"), estimated);
        run(&mut db, &news(&export, &[("SAMPLE11", 7, true)], &[])).unwrap();
        assert_eq!(saved(&db, "SAMPLE11"), (7, true));
    }

    #[test]
    fn an_update_adds_what_is_new_and_is_recorded() {
        let (mut db, export) = library("update");
        run(&mut db, &export).unwrap();
        let food = group(&db, "Food");
        db.rename_group(food, "Recipes").unwrap();
        let unsorted = "SAMPLE11"; // in no folder of the sample
        let dir = news(
            &export,
            &[("NEW1", 2_000_000_000, false), (unsorted, 1, false)],
            &[
                ("17", "Food", 9, &["NEW1", unsorted]),
                ("18", "Cars", 1, &["NEW1"]),
                ("19", "Code", 4, &[]),
            ],
        );
        let done = update(&mut db, &dir, false, 100).unwrap();
        assert_eq!((done.new, done.placed), (1, 3));
        let posts = db.posts(&Filter::default()).unwrap();
        assert_eq!((posts.len(), posts[0].shortcode.as_str()), (13, "NEW1"));
        assert_eq!(
            count(
                &db,
                Filter {
                    group: Some(Some(food)),
                    ..Filter::default()
                }
            ),
            5,
            "both went to the renamed folder"
        );
        group(&db, "Cars");
        let record: (bool, i64, i64, i64, bool) = db
            .conn
            .query_row(
                "SELECT full, started_at, new_posts, placed, finished_at > started_at FROM updates",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(record, (false, 100, 1, 3, true));
        let sql = "SELECT count FROM collection_counts WHERE source_id = ?";
        let counted = |id: &str| -> i64 { db.conn.query_row(sql, [id], |r| r.get(0)).unwrap() };
        assert_eq!((counted("17"), counted("19")), (9, 4));
    }

    #[test]
    fn an_update_with_nothing_new_keeps_undo() {
        let (mut db, export) = library("update-nothing");
        run(&mut db, &export).unwrap();
        db.rename_group(group(&db, "Food"), "Recipes").unwrap();
        let dir = news(
            &export,
            &[("SAMPLE00", 1, false)],
            &[("17", "Food", 3, &[])],
        );
        let done = update(&mut db, &dir, false, 100).unwrap();
        assert_eq!((done.new, done.placed), (0, 0));
        db.undo().unwrap();
        group(&db, "Food");
    }

    #[test]
    fn an_update_that_fails_leaves_no_trace() {
        let (mut db, export) = library("update-fails");
        run(&mut db, &export).unwrap();
        let dir = news(
            &export,
            &[("NEW1", 1, false)],
            &[("17", "Food", 9, &["NEW1"])],
        );
        std::fs::write(
            dir.join("collections.json"),
            r#"[{"name": "X", "ids": ["17"], "file": "X.json"}]"#,
        )
        .unwrap();
        assert!(update(&mut db, &dir, false, 100).is_err());
        assert_eq!(count(&db, Filter::default()), 12);
        let sql =
            "SELECT (SELECT count(*) FROM updates) + (SELECT count(*) FROM collection_counts)";
        assert_eq!(
            db.conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap(),
            0
        );
    }
}
