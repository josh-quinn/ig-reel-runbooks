//! Asks AI for a plan of the folder tree (see `tidy.rs`): describes the folders, checks the answer, and sorts single posts.

use crate::Result;
use crate::db::Post;
use crate::tidy::{self, Choices, HERE, LEVELS, POSTS, Plan, Planned, Present, Sorted, TOP_LEVEL};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const BATCH: usize = 40;
const HASHTAGS: usize = 8;
const CAPTIONS: usize = 5;
/// Shared by the folders of a plan for one folder.
const ALL_CAPTIONS: usize = 160;
/// Above this many folders the request holds no captions.
const MANY: usize = 300;

/// Sends a task with its input and gets JSON of the given shape.
pub type Ask<'a> = &'a dyn Fn(&Value, Value) -> Result<Value>;
type Folders = BTreeMap<i64, Present>;

/// The one folder that a plan is about, and how many levels it can have with itself as the first.
#[derive(Clone, Copy)]
pub struct Root {
    pub id: i64,
    pub levels: usize,
}

/// What the plan is made from: each folder with its numbers, its most common hashtags and a few captions. There are more of
/// both when it is about one folder, because then they are all that says which topics it holds.
pub fn describe(now: &Folders, posts: &HashMap<i64, Post>, root: Option<Root>) -> Vec<Value> {
    let (hashtags, most) = match root {
        Some(_) => (
            4 * HASHTAGS,
            (ALL_CAPTIONS / now.len().max(1)).max(CAPTIONS),
        ),
        None => (HASHTAGS, CAPTIONS),
    };
    let path = |id: i64| {
        let up = std::iter::successors(Some(id), |id| now.get(id)?.parent);
        let mut names: Vec<&str> = up
            .filter_map(|id| Some(now.get(&id)?.name.as_str()))
            .collect();
        names.reverse();
        names.join(crate::db::SEPARATOR)
    };
    now.iter()
        .map(|(id, folder)| {
            let mut counts: HashMap<String, usize> = HashMap::new();
            let (mut own, mut others) = (Vec::new(), Vec::new());
            for (post, by) in &folder.posts {
                let Some(post) = posts.get(post) else {
                    continue;
                };
                let tags: HashSet<String> = post
                    .hashtags
                    .split_whitespace()
                    .map(|t| t.trim_start_matches('#').to_lowercase())
                    .collect();
                for tag in tags {
                    *counts.entry(tag).or_default() += 1;
                }
                let caption: String = post.caption.trim().chars().take(100).collect();
                if !caption.is_empty() {
                    if by == "owner" {
                        own.push(caption)
                    } else {
                        others.push(caption)
                    }
                }
            }
            let mut tags: Vec<(String, usize)> = counts.into_iter().collect();
            tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let tags: Vec<String> = tags.into_iter().take(hashtags).map(|t| t.0).collect();
            let by_owner = folder.posts.values().filter(|by| *by == "owner").count();
            let mut row = json!({"id": id, "path": path(*id), "posts": folder.posts.len(),
                                 "placed_by_owner": by_owner, "hashtags": tags});
            if now.len() <= MANY {
                // The owner's own placements say best what a folder is for.
                let mut captions = spread(own, most);
                let room = most - captions.len();
                captions.extend(spread(others, room));
                row["captions"] = captions.into();
            }
            row
        })
        .collect()
}

/// At most `count` of them, from the first to the last.
fn spread(all: Vec<String>, count: usize) -> Vec<String> {
    let total = all.len();
    let picked: HashSet<usize> = (0..count).map(|i| i * total / count).collect();
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| picked.contains(i))
        .map(|(_, text)| text)
        .collect()
}

/// The largest number of requests that a run can take.
pub fn at_most(now: &Folders) -> usize {
    let posts: usize = now.values().map(|f| f.posts.len()).sum();
    2 + posts.div_ceil(BATCH)
}

/// Asks for a plan, and once more when it has faults or is hard to follow. A plan with faults is never returned.
pub fn plan(
    ask: Ask,
    now: &Folders,
    posts: &HashMap<i64, Post>,
    note: &str,
    root: Option<Root>,
) -> Result<Plan> {
    let task = match root {
        None => format!(
            "Plan a tidier folder tree for this library, one that somebody new to it could follow. `folders` is the present \
             tree. Answer with `tree`, the folders as they should be, and `folders`, where each present folder goes.\n\
             Put related folders inside a broader one. Merge folders about the same thing. Combine small related folders \
             into one broader folder. Remove an empty folder by sending it to the closest one. Give a folder of more than \
             about 60 posts folders inside it when it holds clearly different topics of 8 posts or more.\n\
             At most {TOP_LEVEL} folders at the top level, at most {LEVELS} levels, at least {POSTS} posts in every \
             folder, counting those inside it. Short names in one style, in the language of the present ones. No \
             catch-all such as Misc or Other. Keep what is already clear, with its name.\n\
             A folder at the top level that has folders inside it holds no posts of its own. So plan enough folders inside it \
             that each of its posts has a place, and use `sort` for a present folder whose posts belong in several of them.\n\
             `to` is the key of the folder that takes the posts. Name every present folder exactly once, by its id. Use \
             `sort` only when the posts of one folder belong in different folders: each post then goes to the one of these \
             keys that it fits, and the rest to `to`. Otherwise leave `sort` empty.\n\
             `owner_note` is what the owner asks for, and it comes before these rules."
        ),
        Some(Root { id, levels }) => format!(
            "Organize what is in one folder of a library, so that somebody new to it finds things in it. `folders` holds that \
             folder, with the id {id}, and the folders that are inside it now. Answer with `tree`, the folders that should be \
             inside it, and `folders`, where each present folder goes.\n\
             The folder itself keeps its name and place. It is not in `tree`, its key is `{HERE}`, and a folder of `tree` \
             without a parent is directly inside it.\n\
             Make a folder for each clearly different topic of {POSTS} posts or more. Merge folders about the same thing. \
             Remove an empty folder by sending it to the closest one. At most {TOP_LEVEL} folders beside each other and at most \
             {inside} level(s) of folders inside this one. Short names in one style, in the language of the present ones, that \
             do not repeat the name of this folder. No catch-all such as Misc or Other. Keep what is already clear, with its \
             name.\n\
             `to` is the key of the folder that takes the posts. Name every present folder exactly once, by its id. Folder {id} \
             goes to `{HERE}`. Use `sort` when the posts of a folder belong in different folders, first of all for folder {id}: \
             each post then goes to the one of these keys that it fits, and the rest to `to`. Otherwise leave `sort` empty.\n\
             {loose}\n\
             `owner_note` is what the owner asks for, and it comes before these rules.",
            inside = levels - 1,
            loose = if levels == LEVELS {
                "No post stays directly in the folder itself, so plan enough folders that each of its posts has a place."
            } else {
                "Posts about the folder's subject in general can stay directly in it."
            },
        ),
    };
    let mut input = json!({
        "task": task,
        "owner_note": note,
        "folders": describe(now, posts, root),
    });
    let shape = json!({"type": "object", "required": ["tree", "folders"], "properties": {
        "tree": {"type": "array", "items": {"type": "object", "required": ["key", "name", "parent"], "properties": {
            "key": {"type": "string"}, "name": {"type": "string"}, "parent": {"type": ["string", "null"]}}}},
        "folders": {"type": "array", "items": {"type": "object", "required": ["id", "to", "sort"], "properties": {
            "id": {"type": "integer"}, "to": {"type": "string"},
            "sort": {"type": "array", "items": {"type": "string"}}}}}}});
    let first = ask(&input, shape.clone())?;
    let (usable, problems) = review(&first, now, root);
    if problems.is_empty()
        && let Some(plan) = usable
    {
        return Ok(plan);
    }
    input["your_last_answer"] = first;
    input["problems_to_solve"] = problems.into();
    let (corrected, problems) = review(&ask(&input, shape)?, now, root);
    let why = || {
        format!(
            "Claude made no usable plan, so nothing changed. {}",
            problems.join(" ")
        )
    };
    corrected.or(usable).ok_or_else(|| why().into())
}

/// The plan, if it is usable, and everything that should be better about it.
fn review(answer: &Value, now: &Folders, root: Option<Root>) -> (Option<Plan>, Vec<String>) {
    let Ok(mut plan) = serde_json::from_value::<Plan>(answer.clone()) else {
        return (
            None,
            vec!["The answer does not have the asked shape.".into()],
        );
    };
    for planned in &mut plan.tree {
        planned.parent = planned.parent.take().filter(|p| !p.is_empty());
    }
    if let Some(Root { id, .. }) = root {
        // The folder itself is not for AI to change, whatever the answer says about it.
        plan.within = Some(id);
        plan.tree.retain(|p| p.key != HERE);
        for planned in &mut plan.tree {
            planned.parent.get_or_insert_with(|| HERE.into());
        }
        plan.tree.insert(
            0,
            Planned {
                key: HERE.into(),
                name: now[&id].name.clone(),
                parent: None,
            },
        );
        for home in &mut plan.folders {
            home.sort.retain(|key| key != HERE);
            if home.id == id {
                home.to = HERE.into();
            }
        }
    }
    let faults = tidy::faults(&plan, &now.keys().copied().collect());
    if !faults.is_empty() {
        return (None, faults);
    }
    let levels = root.map_or(LEVELS, |r| r.levels);
    give_places(&mut plan, now, levels);
    // Which posts go where is not known yet. Spread over all folders they can go to, each of these exists in the check.
    let mut open: HashSet<&str> = HashSet::new();
    let mut spread: Vec<Sorted> = Vec::new();
    for home in plan.folders.iter().filter(|h| !h.sort.is_empty()) {
        open.extend(home.sort.iter().chain([&home.to]).map(String::as_str));
        let keys = home.sort.iter().cycle();
        spread.extend(
            now[&home.id]
                .posts
                .keys()
                .zip(keys)
                .map(|(post, key)| (home.id, *post, Some(key.clone()))),
        );
    }
    let tree = tidy::outcome(now, &plan, &spread, &Choices::default()).folders;
    let misses = tidy::misses(&tree, &open, levels);
    (Some(plan), misses)
}

/// Posts that would end up in a folder that holds only folders are sorted among the folders inside it.
fn give_places(plan: &mut Plan, now: &Folders, levels: usize) {
    let mut folders = std::mem::take(&mut plan.folders);
    for home in folders.iter_mut().filter(|h| !now[&h.id].posts.is_empty()) {
        let mut sort: Vec<String> = Vec::new();
        for key in std::mem::take(&mut home.sort) {
            let inside = plan.inside_instead(&key, levels);
            let places = if inside.is_empty() { vec![key] } else { inside };
            for place in places {
                if !sort.contains(&place) {
                    sort.push(place);
                }
            }
        }
        let inside = plan.inside_instead(&home.to, levels);
        if !inside.iter().any(|key| sort.contains(key)) {
            sort.extend(inside);
        }
        home.sort = sort;
    }
    plan.folders = folders;
}

/// The posts that the plan sorts one by one and that have no answer yet, as folder and post.
pub fn missing(now: &Folders, plan: &Plan, sorted: &[Sorted]) -> Vec<(i64, i64)> {
    let done: BTreeSet<(i64, i64)> = sorted
        .iter()
        .map(|(folder, post, _)| (*folder, *post))
        .collect();
    let homes = plan.folders.iter().filter(|h| !h.sort.is_empty());
    homes
        .filter_map(|h| Some((h.id, now.get(&h.id)?)))
        .flat_map(|(id, folder)| folder.posts.keys().map(move |post| (id, *post)))
        .filter(|row| !done.contains(row))
        .collect()
}

#[derive(Deserialize)]
struct Answer {
    posts: Vec<Fit>,
}

#[derive(Deserialize)]
struct Fit {
    row: usize,
    to: Option<String>,
}

/// Sorts one batch. A post without a usable answer fits none of the folders.
pub fn sort(
    ask: Ask,
    plan: &Plan,
    batch: &[(i64, i64)],
    posts: &HashMap<i64, Post>,
    note: &str,
    levels: usize,
) -> Result<Vec<Sorted>> {
    let path = |key: &str| {
        let find = |key: &str| plan.tree.iter().find(|p| p.key == key);
        let up = std::iter::successors(find(key), |p| find(p.parent.as_deref()?));
        let mut names: Vec<&str> = up.map(|p| p.name.trim()).collect();
        names.reverse();
        names.join(crate::db::SEPARATOR)
    };
    let from: BTreeSet<i64> = batch.iter().map(|row| row.0).collect();
    let homes = plan.folders.iter().filter(|h| from.contains(&h.id));
    let allowed: HashMap<i64, &[String]> = homes.map(|h| (h.id, &h.sort[..])).collect();
    let stay = |id: &i64| {
        plan.folders
            .iter()
            .find(|h| h.id == *id && plan.inside_instead(&h.to, levels).is_empty())
            .map(|h| path(&h.to))
    };
    let choices: Vec<Value> = allowed
        .iter()
        .map(|(id, keys)| json!({"from": id, "stay": stay(id), "to": keys.iter().map(|k| json!({"key": k, "folder": path(k)})).collect::<Vec<_>>()}))
        .collect();
    let rows: Vec<Value> = batch
        .iter()
        .enumerate()
        .map(|(row, (folder, post))| {
            let post = posts.get(post);
            let caption: String = post.map(|p| p.caption.chars().take(400).collect()).unwrap_or_default();
            json!({"row": row, "from": folder, "creator": post.map(|p| &p.creator), "caption": caption,
                   "hashtags": post.map(|p| &p.hashtags)})
        })
        .collect();
    let input = json!({
        "task": "Sort these posts. Each row has the `choices` with the same `from`. Its post stays in the folder `stay` unless it \
                 is clearly about the narrower subject of a folder in `to`: then answer with the key of that folder. Answer \
                 null for a post that stays, for one about the subject of `stay` in general, and when in doubt. Where `stay` is \
                 null no post can stay: answer with the key of the folder in `to` that fits best, also when none fits well.",
        "owner_note": note,
        "choices": choices,
        "posts": rows,
    });
    let shape = json!({"type": "object", "required": ["posts"], "properties": {"posts": {"type": "array", "items": {
        "type": "object", "required": ["row", "to"], "properties": {
            "row": {"type": "integer"}, "to": {"type": ["string", "null"]}}}}}});
    let answer: Answer = serde_json::from_value(ask(&input, shape)?)
        .map_err(|_| "Claude gave no usable answer for these posts.")?;
    let fits: HashMap<usize, String> = answer
        .posts
        .into_iter()
        .filter_map(|f| Some((f.row, f.to?)))
        .collect();
    let fit = |(row, (folder, post)): (usize, &(i64, i64))| {
        let key = fits
            .get(&row)
            .filter(|key| allowed.get(folder).is_some_and(|a| a.contains(key)));
        (*folder, *post, key.cloned())
    };
    Ok(batch.iter().enumerate().map(fit).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn post(id: i64, caption: &str, hashtags: &str) -> (i64, Post) {
        let (caption, hashtags) = (caption.to_string(), hashtags.to_string());
        let post = Post {
            id,
            caption,
            hashtags,
            shortcode: format!("P{id}"),
            url: String::new(),
            kind: "video".into(),
            creator: "someone".into(),
            saved_at: 0,
            saved_exact: true,
            duration: 0.0,
            has_picture: false,
            groups: Vec::new(),
        };
        (id, post)
    }

    fn folder(name: &str, parent: Option<i64>, posts: &[(i64, &str)]) -> Present {
        let posts = posts
            .iter()
            .map(|(post, by)| (*post, by.to_string()))
            .collect();
        Present {
            name: name.into(),
            parent,
            icon: None,
            posts,
            position: None,
        }
    }

    fn filled(name: &str, posts: std::ops::Range<i64>) -> Present {
        folder(
            name,
            None,
            &posts.map(|p| (p, "import")).collect::<Vec<_>>(),
        )
    }

    type Asked = RefCell<Vec<Value>>;

    /// Answers one after the other, and what was asked.
    fn script(answers: &[Value]) -> (Asked, impl Fn(&Asked, &Value) -> Result<Value> + use<>) {
        let answers = answers.to_vec();
        (
            RefCell::new(Vec::new()),
            move |asked: &Asked, input: &Value| {
                asked.borrow_mut().push(input.clone());
                answers
                    .get(asked.borrow().len() - 1)
                    .cloned()
                    .ok_or_else(|| "asked too often".into())
            },
        )
    }

    fn answer(tree: Value, folders: Value) -> Value {
        json!({"tree": tree, "folders": folders})
    }

    #[test]
    fn describes_each_folder_with_numbers_hashtags_and_captions() {
        let mut posts: HashMap<i64, Post> = (1..=20)
            .map(|i| {
                post(
                    i,
                    &format!("{i} {}", "long ".repeat(40)),
                    &format!("#Surf waves tag{i}"),
                )
            })
            .collect();
        posts.extend([post(21, "", "waves waves"), post(22, "Mine", "")]);
        let mut sea: Vec<(i64, &str)> = (1..=21).map(|p| (p, "import")).collect();
        sea.push((22, "owner"));
        let now = Folders::from([
            (1, folder("Outdoors", None, &[])),
            (2, folder("Sea", Some(1), &sea)),
        ]);
        let found = describe(&now, &posts, None);
        assert_eq!(
            found[0],
            json!({"id": 1, "path": "Outdoors", "posts": 0, "placed_by_owner": 0, "hashtags": [], "captions": []})
        );
        assert_eq!(
            (
                &found[1]["path"],
                &found[1]["posts"],
                &found[1]["placed_by_owner"]
            ),
            (&json!("Outdoors / Sea"), &json!(22), &json!(1))
        );
        let tags = found[1]["hashtags"].as_array().unwrap();
        assert_eq!(
            (tags.len(), &tags[0], &tags[1]),
            (8, &json!("waves"), &json!("surf"))
        );
        let captions = found[1]["captions"].as_array().unwrap();
        assert_eq!((captions.len(), &captions[0]), (5, &json!("Mine")));
        assert!(
            captions[1..]
                .iter()
                .all(|c| c.as_str().unwrap().chars().count() == 100)
        );
    }

    #[test]
    fn a_very_large_tree_is_described_without_captions() {
        let posts = HashMap::from([post(1, "A caption", "surf")]);
        let tree = |count| -> Folders {
            (1..=count)
                .map(|i| (i, folder(&format!("F{i}"), None, &[(1, "import")])))
                .collect()
        };
        assert_eq!(
            describe(&tree(300), &posts, None)[0]["captions"],
            json!(["A caption"])
        );
        let large = &describe(&tree(301), &posts, None)[0];
        assert_eq!(
            (large.get("captions"), &large["hashtags"]),
            (None, &json!(["surf"]))
        );
    }

    #[test]
    fn a_good_plan_takes_one_request() {
        let now = Folders::from([(1, filled("Hikes", 0..4)), (2, filled("Walks", 4..8))]);
        let good = answer(
            json!([{"key": "out", "name": "Outdoors", "parent": ""}]),
            json!([{"id": 1, "to": "out", "sort": []}, {"id": 2, "to": "out", "sort": []}]),
        );
        let (asked, reply) = script(&[good]);
        let made = plan(
            &|input, _| reply(&asked, input),
            &now,
            &HashMap::new(),
            "keep it small",
            None,
        )
        .unwrap();
        assert_eq!(
            (made.tree[0].parent.as_deref(), made.folders.len()),
            (None, 2)
        );
        assert_eq!(
            (asked.borrow().len(), &asked.borrow()[0]["owner_note"]),
            (1, &json!("keep it small"))
        );
    }

    #[test]
    fn a_plan_for_one_folder_leaves_the_folder_itself_alone() {
        let now = Folders::from([
            (3, filled("Food", 1..21)),
            (4, folder("Soup", Some(3), &[(30, "import")])),
        ]);
        // It says what it should not: a new name for the folder, and that it goes into a folder inside itself.
        let tree = json!([{"key": "here", "name": "Meals", "parent": null}, {"key": "cake", "name": "Cakes", "parent": null},
                          {"key": "warm", "name": "Warm", "parent": "here"}]);
        let folders = json!([{"id": 3, "to": "cake", "sort": ["here", "cake", "warm"]}, {"id": 4, "to": "warm", "sort": []}]);
        let (asked, reply) = script(&[answer(tree, folders)]);
        let root = Some(Root { id: 3, levels: 3 });
        let posts: HashMap<i64, Post> = (1..21).map(|id| post(id, "A caption", "")).collect();
        let made = plan(&|input, _| reply(&asked, input), &now, &posts, "", root).unwrap();
        let mut expected = tidy::tests::plan(
            &[
                ("here", "Food", ""),
                ("cake", "Cakes", "here"),
                ("warm", "Warm", "here"),
            ],
            &[(3, "here", &["cake", "warm"]), (4, "warm", &[])],
        );
        expected.within = Some(3);
        assert_eq!(made, expected);
        let asked = asked.borrow();
        assert_eq!(asked.len(), 1);
        assert!(asked[0]["task"].as_str().unwrap().contains("the id 3"));
        assert_eq!(
            asked[0]["folders"][0]["captions"].as_array().unwrap().len(),
            20
        );
    }

    #[test]
    fn a_top_level_folder_with_folders_inside_keeps_no_posts() {
        // Claude leaves the posts of Food in Food, sends Recipes there too, and sorts Mixed into Food itself.
        let now = Folders::from([
            (1, filled("Food", 1..9)),
            (2, folder("Soup", Some(1), &[(20, "import")])),
            (3, filled("Recipes", 30..38)),
            (4, filled("Mixed", 40..48)),
            (5, folder("Empty", None, &[])),
        ]);
        let tree = json!([{"key": "food", "name": "Food", "parent": null}, {"key": "soup", "name": "Soup", "parent": "food"},
                          {"key": "cake", "name": "Cakes", "parent": "food"}, {"key": "pie", "name": "Pies", "parent": "cake"},
                          {"key": "sea", "name": "Sea", "parent": null}]);
        let folders = json!([{"id": 1, "to": "food", "sort": []}, {"id": 2, "to": "soup", "sort": []},
                             {"id": 3, "to": "food", "sort": ["cake"]}, {"id": 4, "to": "sea", "sort": ["food"]},
                             {"id": 5, "to": "food", "sort": []}]);
        let (asked, reply) = script(&[answer(tree, folders)]);
        let made = plan(
            &|input, _| reply(&asked, input),
            &now,
            &HashMap::new(),
            "",
            None,
        )
        .unwrap();
        let sort: Vec<Vec<&str>> = made
            .folders
            .iter()
            .map(|h| h.sort.iter().map(String::as_str).collect())
            .collect();
        let inside = vec!["soup", "cake", "pie"];
        assert_eq!(sort, [inside.clone(), vec![], vec!["cake"], inside, vec![]]);
        // For these posts staying is no choice.
        let batch = [(1, 1), (4, 40)];
        let (asked, reply) = script(&[json!({"posts": [{"row": 0, "to": "pie"}]})]);
        let sorted = sort_in(&|input, _| reply(&asked, input), &made, &batch, LEVELS);
        assert_eq!(sorted, [(1, 1, Some("pie".to_string())), (4, 40, None)]);
        let stay = |from: i64| {
            let choices = asked.borrow()[0]["choices"].clone();
            let mut choices = choices.as_array().unwrap().iter();
            choices.find(|c| c["from"] == from).unwrap()["stay"].clone()
        };
        assert_eq!((stay(1), stay(4)), (Value::Null, json!("Sea")));
    }

    #[test]
    fn a_folder_inside_another_may_keep_posts() {
        let now = Folders::from([(3, filled("Music", 1..21))]);
        let tree = json!([{"key": "jazz", "name": "Jazz", "parent": null}]);
        let folders = json!([{"id": 3, "to": "here", "sort": ["jazz"]}]);
        let (asked, reply) = script(&[answer(tree, folders), json!({"posts": []})]);
        let ask = |input: &Value, _| reply(&asked, input);
        let root = Some(Root { id: 3, levels: 2 });
        let made = plan(&ask, &now, &HashMap::new(), "", root).unwrap();
        sort_in(&ask, &made, &[(3, 1)], 2);
        assert_eq!(asked.borrow()[1]["choices"][0]["stay"], "Music");
    }

    fn sort_in(ask: Ask, plan: &Plan, batch: &[(i64, i64)], levels: usize) -> Vec<Sorted> {
        sort(ask, plan, batch, &HashMap::new(), "", levels).unwrap()
    }

    #[test]
    fn a_wrong_plan_is_corrected_once_with_its_problems() {
        let now = Folders::from([(1, filled("Hikes", 0..4)), (2, filled("Walks", 4..8))]);
        let tree = json!([{"key": "out", "name": "Outdoors", "parent": null}]);
        let lost = answer(tree.clone(), json!([{"id": 1, "to": "out", "sort": []}]));
        let good = answer(
            tree,
            json!([{"id": 1, "to": "out", "sort": []}, {"id": 2, "to": "out", "sort": []}]),
        );
        let (asked, reply) = script(&[lost.clone(), good]);
        assert!(
            plan(
                &|input, _| reply(&asked, input),
                &now,
                &HashMap::new(),
                "",
                None
            )
            .is_ok()
        );
        assert_eq!(
            asked.borrow()[1]["problems_to_solve"],
            json!(["Folder 2 has no home."])
        );
        assert_eq!(asked.borrow()[1]["your_last_answer"], lost);

        for wrong in [lost.clone(), Value::Null] {
            let (asked, reply) = script(&[lost.clone(), wrong]);
            let error = plan(
                &|input, _| reply(&asked, input),
                &now,
                &HashMap::new(),
                "",
                None,
            )
            .unwrap_err()
            .to_string();
            assert!(
                error.starts_with("Claude made no usable plan, so nothing changed."),
                "{error}"
            );
            assert_eq!(asked.borrow().len(), 2);
        }
    }

    #[test]
    fn a_plan_that_misses_a_limit_is_corrected_once_and_then_used() {
        let now = Folders::from([(1, filled("Hikes", 0..2)), (2, filled("Code", 4..90))]);
        let small = |name: &str| {
            answer(
                json!([{"key": "h", "name": name, "parent": null}, {"key": "c", "name": "Code", "parent": null}, {"key": "g", "name": "Git", "parent": "c"}]),
                json!([{"id": 1, "to": "h", "sort": []}, {"id": 2, "to": "c", "sort": ["g"]}]),
            )
        };
        let (asked, reply) = script(&[small("One"), small("Two")]);
        let made = plan(
            &|input, _| reply(&asked, input),
            &now,
            &HashMap::new(),
            "",
            None,
        )
        .unwrap();
        assert_eq!(made.tree[0].name, "Two");
        assert_eq!(
            asked.borrow()[1]["problems_to_solve"],
            json!(["One has 2 posts, fewer than 4."]),
            "Code and Git are still open"
        );
        // A correction that is worse than the first answer is not used.
        let (asked, reply) = script(&[small("One"), Value::Null]);
        assert_eq!(
            plan(
                &|input, _| reply(&asked, input),
                &now,
                &HashMap::new(),
                "",
                None
            )
            .unwrap()
            .tree[0]
                .name,
            "One"
        );
    }

    #[test]
    fn sorts_a_batch_only_into_the_folders_of_the_plan() {
        let split = tidy::tests::plan(
            &[
                ("code", "Code", ""),
                ("git", "Git", "code"),
                ("sea", "Sea", ""),
            ],
            &[
                (1, "code", &["git"]),
                (2, "sea", &["git", "sea"]),
                (3, "sea", &[]),
            ],
        );
        let now = Folders::from([
            (1, filled("Code", 10..13)),
            (2, folder("Mixed", None, &[(10, "owner"), (20, "import")])),
            (3, filled("Sea", 30..40)),
        ]);
        let all = missing(&now, &split, &[]);
        assert_eq!(all, [(1, 10), (1, 11), (1, 12), (2, 10), (2, 20)]);
        let posts = HashMap::from([post(10, "Undo a commit", "git")]);
        // Row 1 names a folder of the plan that is not for its folder, row 2 none, row 4 is left out, row 9 does not exist.
        let (asked, reply) = script(&[
            json!({"posts": [{"row": 0, "to": "git"}, {"row": 1, "to": "sea"}, {"row": 2, "to": null}, {"row": 3, "to": "sea"}, {"row": 9, "to": "git"}]}),
        ]);
        let sorted = sort(
            &|input, _| reply(&asked, input),
            &split,
            &all,
            &posts,
            "",
            2,
        )
        .unwrap();
        let key = |key: &str| Some(key.to_string());
        assert_eq!(
            sorted,
            [
                (1, 10, key("git")),
                (1, 11, None),
                (1, 12, None),
                (2, 10, key("sea")),
                (2, 20, None)
            ]
        );
        assert_eq!(missing(&now, &split, &sorted), []);
        assert_eq!(missing(&now, &split, &sorted[..4]), [(2, 20)]);
        let asked = &asked.borrow()[0];
        assert_eq!(asked["posts"][0]["caption"], "Undo a commit");
        let of_code = asked["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["from"] == 1)
            .unwrap();
        assert_eq!(
            of_code["to"],
            json!([{"key": "git", "folder": "Code / Git"}])
        );
        // Where a post stays when it fits none of them. Without it everything goes to the closest one.
        assert_eq!(of_code["stay"], "Code");
        assert!(sort(&|_, _| Ok(Value::Null), &split, &all, &posts, "", 2).is_err());
    }

    #[test]
    fn the_upper_bound_counts_two_plans_and_every_post_once_per_folder() {
        assert_eq!(at_most(&Folders::new()), 2);
        assert_eq!(
            at_most(&Folders::from([
                (1, filled("A", 0..40)),
                (2, filled("B", 0..1))
            ])),
            4
        );
    }
}
