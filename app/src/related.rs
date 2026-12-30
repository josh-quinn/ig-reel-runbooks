//! Finds the saved items that belong to one: they share rare words, and folders count a little. No AI and no request.
//! The limits come from 106 pairs that the owner marked as useful or not.

use crate::Result;
use crate::asking::Source;
use crate::db::{Db, rows};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const SHOWN: usize = 5;
/// Items below this have too little in common.
const LEAST: f64 = 0.15;
/// One shared word was wrong in half of the cases.
const WORDS: usize = 2;
/// Words with less weight are in too many items to connect any.
const RARE: f64 = 2.2;
/// A text with few words does not make each of them important.
const SHORT: f64 = 8.0;
/// A larger folder says little about why two items belong together.
const SMALL_FOLDER: usize = 40;

/// Words that connect nothing, also when they are rare here.
static FILLER: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    "about after again all also always and another any anything are around back because been before being best \
    bio both but can check clip com comment comments could creator creator's creators credit credits day days \
    did does doing don't done each every everything explore explorepage first five follow follow4follow for four \
    free from full fyp get give given gives going good got great had has have her here him his how http https \
    i'm instagood instagram into it's its just keep keeps know let lets like line link look looks love made make \
    many mine more most much need never new not nothing now one only our out over part people per post really \
    reel reels reelsinstagram said save say saying says see send share she should some something speaker \
    speaker's start starts stated tag take takes talk than that the their them then there these they thing \
    things think this those three time too took trending two use using very via video viral want was way what \
    when where which while who why will with without would www you your"
    .split(' ')
    .collect()
});

#[derive(Serialize)]
pub struct Related {
    #[serde(flatten)]
    pub item: Source,
    /// The words both have, the most telling first, as they are written in the item that was asked about.
    pub words: Vec<String>,
    pub same_creator: bool,
    /// A small folder that holds both.
    pub folder: Option<String>,
}

/// What is known about a post, and about its runbook if it has one.
#[derive(Default)]
struct Text {
    creator: String,
    caption: String,
    /// Each word by its stem, with how much its place counts and how it was written first.
    words: HashMap<String, (f64, String)>,
}

impl Text {
    fn add(&mut self, text: &str, counts: f64) {
        for word in words(text) {
            let known = self.words.entry(stem(&word)).or_insert((counts, word));
            known.0 = known.0.max(counts);
        }
    }
}

/// Letters that some captions take from the mathematical signs to look bold or handwritten.
fn plain(c: char) -> char {
    match c as u32 {
        n @ 0x1D400..=0x1D6A3 => match (n - 0x1D400) % 52 {
            i @ 0..26 => (b'a' + i as u8) as char,
            i => (b'a' + (i - 26) as u8) as char,
        },
        0x2019 => '\'',
        _ => c,
    }
}

/// Words of three letters or more, without links, names of accounts and filler.
fn words(text: &str) -> Vec<String> {
    let text: String = text.chars().map(plain).collect();
    let text = text.to_lowercase();
    let parts = text.split_whitespace().filter(|w| !w.contains("://"));
    parts
        .flat_map(|w| w.split('@').next())
        .flat_map(|w| w.split(|c: char| !c.is_alphanumeric() && !"'-_".contains(c)))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| w.chars().count() > 2 && !w.chars().all(char::is_numeric))
        .filter(|w| !FILLER.contains(w))
        .map(str::to_string)
        .collect()
}

/// `repos` and `repo`, `painting` and `paints` are the same word here. Short words keep their ending.
fn stem(word: &str) -> String {
    for (end, instead) in [("ing", ""), ("ies", "y"), ("es", ""), ("s", "")] {
        match word.strip_suffix(end) {
            Some(start) if start.chars().count() >= 4 => return format!("{start}{instead}"),
            _ => {}
        }
    }
    word.to_string()
}

fn texts(db: &Db) -> Result<HashMap<i64, Text>> {
    let mut found = HashMap::new();
    let sql = "SELECT id, creator, caption, hashtags FROM posts";
    let posts = rows(&db.conn, sql, |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?))
    })?;
    for (id, creator, caption, hashtags) in posts {
        let caption: String = caption;
        let mut text = Text::default();
        text.add(&hashtags, 1.5);
        text.add(&caption, 1.0);
        (text.creator, text.caption) = (creator, caption);
        found.insert(id, text);
    }
    if db.has_runbooks()? {
        for (from, counts) in [
            ("n.title FROM notes n", 2.0),
            ("replace(n.value, '-', ' ') FROM note_tags n", 2.0),
            ("n.summary FROM notes n", 1.5),
            ("n.overview FROM notes n", 1.0),
        ] {
            let sql = format!("SELECT p.id, {from} JOIN posts p USING (shortcode)");
            for (id, part) in rows(&db.conn, &sql, |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))? {
                let id: i64 = id;
                if let Some(text) = found.get_mut(&id) {
                    text.add(&part, counts);
                }
            }
        }
    }
    Ok(found)
}

/// How rare each word is that more than one item has. A word that one creator puts under everything counts half.
fn rarity(texts: &HashMap<i64, Text>) -> HashMap<&str, f64> {
    let mut seen: HashMap<&str, (f64, HashSet<&str>)> = HashMap::new();
    for text in texts.values() {
        for word in text.words.keys() {
            let (count, creators) = seen.entry(word).or_default();
            *count += 1.0;
            creators.insert(&text.creator);
        }
    }
    let creators: HashSet<&str> = texts.values().map(|t| &*t.creator).collect();
    let (items, creators) = (texts.len() as f64, creators.len() as f64);
    seen.into_iter()
        .filter(|(_, (count, _))| *count > 1.0)
        .map(|(word, (count, by))| match by.len() {
            1 => (word, (items / count).ln() / 2.0),
            by => (word, (items / count).min(creators / by as f64).ln()),
        })
        .collect()
}

impl Db {
    /// The items that have most in common with this one, the closest first. Few or none when little fits.
    pub fn related(&self, id: i64) -> Result<Vec<Related>> {
        let texts = texts(self)?;
        let Some(asked) = texts.get(&id) else {
            return Ok(Vec::new());
        };
        let rarity = rarity(&texts);
        let weight = |word: &str, counts: f64| rarity.get(word).map_or(0.0, |rare| rare * counts);
        let length = |text: &Text| {
            let all = text.words.iter().map(|(word, (n, _))| weight(word, *n));
            all.map(|w| w * w).sum::<f64>().sqrt().max(SHORT)
        };
        let mine: Vec<(&str, f64)> = asked
            .words
            .iter()
            .filter(|(word, _)| rarity.get(word.as_str()).is_some_and(|rare| *rare >= RARE))
            .map(|(word, (counts, _))| (word.as_str(), weight(word, *counts) / length(asked)))
            .collect();
        let folders = self.folders_with(id)?;
        let mut close = Vec::new();
        for (other, text) in &texts {
            let again = !text.caption.is_empty() && text.caption == asked.caption;
            if *other == id || again {
                continue;
            }
            let mut shared: Vec<(f64, &str)> = mine
                .iter()
                .filter_map(|(word, w)| {
                    let (counts, _) = text.words.get(*word)?;
                    Some((w * weight(word, *counts), *word))
                })
                .collect();
            if shared.len() < WORDS {
                continue;
            }
            let length = length(text);
            shared.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
            let together = folders.iter().filter(|(_, posts)| posts.contains(other));
            let score = shared.iter().map(|(w, _)| w / length).sum::<f64>()
                + together
                    .map(|(_, posts)| 0.25 / (posts.len() as f64 + 2.0).log2())
                    .sum::<f64>();
            if score >= LEAST {
                close.push((score, *other, shared));
            }
        }
        close.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        close.truncate(SHOWN);
        let mut found = Vec::new();
        for (_, other, shared) in close {
            let small =
                |posts: &HashSet<i64>| posts.len() <= SMALL_FOLDER && posts.contains(&other);
            let folder = folders.iter().find(|(_, posts)| small(posts));
            let first = shared.iter().take(3);
            for item in self.sources(&[other])? {
                found.push(Related {
                    item,
                    words: first
                        .clone()
                        .map(|(_, w)| asked.words[*w].1.clone())
                        .collect(),
                    same_creator: texts[&other].creator == asked.creator,
                    folder: folder.map(|(name, _)| name.clone()),
                });
            }
        }
        Ok(found)
    }

    /// The folders of a post and all posts in each, the smallest first.
    fn folders_with(&self, post: i64) -> Result<Vec<(String, HashSet<i64>)>> {
        let sql = format!(
            "SELECT g.id, g.name, m.post_id FROM groups g JOIN membership m ON m.group_id = g.id
             WHERE g.id IN (SELECT group_id FROM membership WHERE post_id = {post})"
        );
        let mut found: HashMap<i64, (String, HashSet<i64>)> = HashMap::new();
        for (id, name, member) in rows(&self.conn, &sql, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        {
            let folder = found.entry(id).or_insert((name, HashSet::new()));
            folder.1.insert(member);
        }
        let mut found: Vec<_> = found.into_values().collect();
        found.sort_by(|a, b| a.1.len().cmp(&b.1.len()).then(a.0.cmp(&b.0)));
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Section;
    use crate::{runbooks, test_dir};
    use rusqlite::params;

    /// Posts by creator, caption and hashtags, with ids from 1, after 40 that have nothing in common.
    fn library(name: &str, posts: &[(&str, &str, &str)]) -> Db {
        let dir = test_dir(name);
        let db = Db::open(&dir.join("app.db"), &dir).unwrap();
        let add = |id: usize, (creator, caption, tags): (&str, &str, &str)| {
            let sql =
                "INSERT INTO posts VALUES (?1, 'S' || ?1, '', 'video', ?2, ?3, ?4, ?1, 1, 0, 0)";
            db.conn
                .execute(sql, params![id as i64, creator, caption, tags])
                .unwrap();
        };
        for (i, post) in posts.iter().enumerate() {
            add(i + 1, *post);
        }
        for i in 100..140 {
            add(i, (&format!("maker{i}"), &format!("word{i} other{i}"), ""));
        }
        db
    }

    fn ids(found: &[Related]) -> Vec<i64> {
        found.iter().map(|r| r.item.post.id).collect()
    }

    #[test]
    fn finds_items_that_share_rare_words_and_says_which() {
        let posts = [
            ("ann", "Sourdough starter, step by step", "baking bread"),
            ("ben", "My sourdough bread", "baking"),
            ("cat", "Surf paddle technique", "surfing"),
            ("ann", "Only bread", ""),
        ];
        let db = library("related-words", &posts);
        let found = db.related(1).unwrap();
        assert_eq!(ids(&found), [2]); // one shared word is not enough
        let mut words = found[0].words.clone();
        words.sort_unstable();
        assert_eq!(words, ["baking", "bread", "sourdough"]);
        assert!(!found[0].same_creator && found[0].folder.is_none());
        assert!(ids(&db.related(3).unwrap()).is_empty());
        assert!(ids(&db.related(999).unwrap()).is_empty());
    }

    #[test]
    fn leaves_out_filler_links_accounts_and_the_same_caption() {
        let posts = [
            (
                "ann",
                "Follow @surfclub and save this video https://surf.example/wave",
                "",
            ),
            (
                "ben",
                "Follow @surfclub and share this video https://surf.example/wave",
                "",
            ),
            ("cat", "Dawn hike above clouds", "hiking"),
            ("dan", "Dawn hike above clouds", "hiking"),
        ];
        let db = library("related-filler", &posts);
        assert!(ids(&db.related(1).unwrap()).is_empty());
        assert!(ids(&db.related(3).unwrap()).is_empty());
    }

    #[test]
    fn reads_decorated_letters_and_endings() {
        assert_eq!(
            words("𝑺𝒆𝒓𝒆𝒏𝒊𝒕𝒚 𝗥𝘂𝘀𝘁 #Hiking, don’t"),
            ["serenity", "rust", "hiking"]
        );
        assert_eq!(
            (stem("painting"), stem("stories")),
            ("paint".into(), "story".into())
        );
    }

    #[test]
    fn a_runbook_and_a_small_folder_bring_items_closer() {
        let posts = [
            ("ann", "Watch until the end", ""),
            ("ben", "Undo mistakes with git reflog", ""),
            ("cat", "Git reflog: mistakes undo", ""),
        ];
        let mut db = library("related-runbook", &posts);
        assert!(ids(&db.related(1).unwrap()).is_empty());
        runbooks::tests::tables(&db);
        runbooks::tests::add(&db, "S1", "Undo a git mistake", "coding", &[], "");
        assert_eq!(ids(&db.related(1).unwrap()), [3, 2]);
        let folder = db.create_group("Git", None, Section::Posts).unwrap();
        db.place(&[1, 2], &[folder], &[], false).unwrap();
        let found = db.related(1).unwrap();
        assert_eq!(ids(&found), [2, 3]);
        assert_eq!(
            (found[0].folder.as_deref(), &found[1].folder),
            (Some("Git"), &None)
        );
        assert!(
            db.related(3)
                .unwrap()
                .iter()
                .any(|r| r.item.title.as_deref() == Some("Undo a git mistake"))
        );
    }
}
