//! A plan for a tidier folder tree: what is wrong with it, what it would do, and doing it.
//! It is a target tree plus one home for every folder, so nothing depends on the order of its parts.

use crate::Result;
use crate::db::{self, Db, Section};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const TOP_LEVEL: usize = 12;
pub const LEVELS: usize = 3;
pub const POSTS: usize = 4;
const NAME: usize = 60;
const CATCH_ALL: [&str; 10] = [
    "misc",
    "miscellaneous",
    "other",
    "others",
    "various",
    "general",
    "random",
    "stuff",
    "unsorted",
    "uncategorized",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub tree: Vec<Planned>,
    pub folders: Vec<Home>,
}

/// A folder as it should be. `key` and `parent` only connect the parts of one plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
}

/// Where the posts of an existing folder go. With `sort` each goes to the one of these that it fits, and the rest to `to`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Home {
    pub id: i64,
    pub to: String,
    #[serde(default)]
    pub sort: Vec<String>,
}

/// One sorted post: the folder it was in, the post, and the key it fits. `None` fits none of them.
pub type Sorted = (i64, i64, Option<String>);

/// What the owner changed in the review.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    /// Folders that stay as they are.
    pub folders: BTreeSet<i64>,
    /// Posts that are not sorted but go with their folder, as folder and post.
    pub posts: BTreeSet<(i64, i64)>,
    /// Other names for planned folders, by key.
    pub names: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Planning,
    Ready,
    Failed,
    Discarded,
    Applied,
}

#[derive(Debug, Serialize)]
pub struct Stored {
    pub state: State,
    pub note: String,
    /// Why it failed.
    pub reason: Option<String>,
    pub plan: Option<Plan>,
    pub sorted: Vec<Sorted>,
    pub choices: Choices,
}

/// A folder of the library as it is now, with who placed each post.
#[derive(Clone, Debug)]
pub struct Present {
    pub name: String,
    pub parent: Option<i64>,
    pub icon: Option<String>,
    pub posts: BTreeMap<i64, String>,
    /// Where the owner put it among the folders beside it.
    pub position: Option<i64>,
}

/// A folder of the new tree.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Folder {
    /// The existing folder that becomes this one. `None` is a new folder.
    pub id: Option<i64>,
    /// `None` is a folder that the plan leaves alone.
    pub key: Option<String>,
    pub name: String,
    /// Its place in the list of folders.
    pub parent: Option<usize>,
    pub icon: Option<String>,
    /// The existing folders that its own posts come from.
    pub from: BTreeSet<i64>,
    pub posts: BTreeMap<i64, String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Outcome {
    pub folders: Vec<Folder>,
    /// For each existing folder the one in `folders` that takes over its collections.
    pub homes: BTreeMap<i64, usize>,
}

/// What makes a plan unusable. `known` are the folders it has to cover.
pub fn faults(plan: &Plan, known: &BTreeSet<i64>) -> Vec<String> {
    let mut found = Vec::new();
    let mut parents: HashMap<&str, Option<&str>> = HashMap::new();
    let mut names = HashSet::new();
    for Planned { key, name, parent } in &plan.tree {
        if parents.insert(key, parent.as_deref()).is_some() {
            found.push(format!("\"{key}\" is used twice."));
        }
        if !fits_as_name(name) {
            found.push(format!(
                "\"{key}\" needs a name of 1 to {NAME} characters without \"{}\".",
                db::SEPARATOR
            ));
        } else if !names.insert((parent, name.trim().to_lowercase())) {
            found.push(format!(
                "Two folders named \"{}\" are in the same place.",
                name.trim()
            ));
        }
    }
    for Planned { key, parent, .. } in &plan.tree {
        if let Some(parent) = parent
            && !parents.contains_key(parent.as_str())
        {
            found.push(format!(
                "\"{key}\" is inside \"{parent}\", which is not in the tree."
            ));
        }
        let up = std::iter::successors(Some(key.as_str()), |k| parents.get(k).copied().flatten());
        if up.skip(1).take(plan.tree.len()).any(|k| k == key) {
            found.push(format!("\"{key}\" is inside itself."));
        }
    }
    let mut homes: BTreeMap<i64, usize> = known.iter().map(|id| (*id, 0)).collect();
    for home in &plan.folders {
        match homes.get_mut(&home.id) {
            Some(count) => *count += 1,
            None => found.push(format!("Folder {} does not exist.", home.id)),
        }
        for key in std::iter::once(&home.to).chain(&home.sort) {
            if !parents.contains_key(key.as_str()) {
                found.push(format!(
                    "Folder {} goes to \"{key}\", which is not in the tree.",
                    home.id
                ));
            }
        }
    }
    for (id, count) in homes {
        match count {
            0 => found.push(format!("Folder {id} has no home.")),
            1 => {}
            _ => found.push(format!("Folder {id} has {count} homes.")),
        }
    }
    found
}

fn fits_as_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name.chars().count() <= NAME && !name.contains(db::SEPARATOR)
}

/// What makes a usable plan harder to follow. Folders in `open` still get posts.
pub fn misses(folders: &[Folder], open: &HashSet<&str>) -> Vec<String> {
    let mut found = Vec::new();
    let top = folders.iter().filter(|f| f.parent.is_none()).count();
    if top > TOP_LEVEL {
        found.push(format!(
            "{top} folders are at the top level, more than {TOP_LEVEL}."
        ));
    }
    let up = |at: usize| std::iter::successors(Some(at), |at| folders[*at].parent);
    let mut inside: Vec<HashSet<i64>> = vec![HashSet::new(); folders.len()];
    let mut unknown = vec![false; folders.len()];
    for (at, folder) in folders.iter().enumerate() {
        for holder in up(at) {
            inside[holder].extend(folder.posts.keys());
            unknown[holder] |= folder.key.as_deref().is_some_and(|k| open.contains(k));
        }
    }
    // Folders that the plan leaves alone are the owner's own business.
    for (at, folder) in folders.iter().enumerate().filter(|(_, f)| f.key.is_some()) {
        let (name, level, count) = (&folder.name, up(at).count(), inside[at].len());
        if level > LEVELS {
            found.push(format!(
                "{name} is on level {level}, below the {LEVELS} that are easy to follow."
            ));
        }
        if !unknown[at] && count < POSTS {
            found.push(match count {
                0 => format!("{name} has no posts."),
                1 => format!("{name} has 1 post, fewer than {POSTS}."),
                _ => format!("{name} has {count} posts, fewer than {POSTS}."),
            });
        }
        if CATCH_ALL.contains(&name.to_lowercase().as_str()) {
            found.push(format!("{name} says nothing about what is in it."));
        }
    }
    found
}

/// Adds a post to a folder. That the owner placed it is never forgotten.
fn join(posts: &mut BTreeMap<i64, String>, post: i64, by: &str) {
    let held = posts.entry(post).or_insert_with(|| by.to_string());
    if by == "owner" {
        *held = by.to_string();
    }
}

/// The new tree. The review shows it and applying writes it, so what was shown is what happens. Expects a plan without faults.
pub fn outcome(
    now: &BTreeMap<i64, Present>,
    plan: &Plan,
    sorted: &[Sorted],
    choices: &Choices,
) -> Outcome {
    // The folders that the plan may touch. All others stay: the unticked ones, and those made after the plan.
    let homes: BTreeMap<i64, &Home> = plan
        .folders
        .iter()
        .filter(|h| now.contains_key(&h.id) && !choices.folders.contains(&h.id))
        .map(|h| (h.id, h))
        .collect();
    let fits: HashMap<(i64, i64), &str> = sorted
        .iter()
        .filter(|(folder, post, _)| !choices.posts.contains(&(*folder, *post)))
        .filter_map(|(folder, post, key)| {
            let key = homes
                .get(folder)?
                .sort
                .iter()
                .find(|k| Some(*k) == key.as_ref())?;
            Some(((*folder, *post), key.as_str()))
        })
        .collect();
    let looked_at: HashSet<(i64, i64)> = sorted
        .iter()
        .map(|(folder, post, _)| (*folder, *post))
        .collect();
    let mut content: HashMap<&str, (BTreeSet<i64>, BTreeMap<i64, String>)> = HashMap::new();
    for (id, home) in &homes {
        content.entry(&home.to).or_default().0.insert(*id);
        for (post, by) in &now[id].posts {
            let (key, by) = match fits.get(&(*id, *post)) {
                Some(key) => (*key, "ai"),
                // AI looked at it and it fits here.
                None if by == "new" && looked_at.contains(&(*id, *post)) => {
                    (home.to.as_str(), "import")
                }
                None => (home.to.as_str(), by.as_str()),
            };
            let (from, posts) = content.entry(key).or_default();
            from.insert(*id);
            join(posts, *post, by);
        }
    }
    // Only folders that get something are made, and those around them.
    let parents: HashMap<&str, Option<&str>> = plan
        .tree
        .iter()
        .map(|p| (p.key.as_str(), p.parent.as_deref()))
        .collect();
    let up = |key| std::iter::successors(Some(key), |k: &&str| parents.get(k).copied().flatten());
    let needed: HashSet<&str> = content.keys().flat_map(|key| up(*key)).collect();

    let mut folders: Vec<Folder> = Vec::new();
    let mut by_key: HashMap<&str, usize> = HashMap::new();
    let mut by_id: HashMap<i64, usize> = HashMap::new();
    let holds_one_that_stays = |id: i64| {
        now.iter()
            .any(|(child, f)| f.parent == Some(id) && !homes.contains_key(child))
    };
    for planned in plan.tree.iter().filter(|p| needed.contains(p.key.as_str())) {
        // The largest folder that goes there becomes it, so that links and open pages keep working.
        let becomes = homes.values().filter(|h| h.to == planned.key).map(|h| h.id);
        let id =
            becomes.max_by_key(|id| (holds_one_that_stays(*id), now[id].posts.len(), Reverse(*id)));
        let (from, posts) = content.remove(planned.key.as_str()).unwrap_or_default();
        let name = choices.names.get(&planned.key).unwrap_or(&planned.name);
        by_key.insert(&planned.key, folders.len());
        by_id.extend(id.map(|id| (id, folders.len())));
        folders.push(Folder {
            id,
            key: Some(planned.key.clone()),
            name: name.trim().to_string(),
            parent: None,
            icon: id.and_then(|id| now[&id].icon.clone()),
            from,
            posts,
        });
    }
    let stays = |id: i64, from: BTreeSet<i64>, posts: BTreeMap<i64, String>| Folder {
        id: Some(id),
        key: None,
        name: now[&id].name.clone(),
        parent: None,
        icon: now[&id].icon.clone(),
        from,
        posts,
    };
    for (id, folder) in now.iter().filter(|(id, _)| !homes.contains_key(id)) {
        by_id.insert(*id, folders.len());
        folders.push(stays(*id, BTreeSet::from([*id]), folder.posts.clone()));
    }
    // A folder that would go stays, empty, while it holds one that stays.
    for id in now.keys().filter(|id| !homes.contains_key(id)) {
        let mut around = now[id].parent;
        while let Some(id) = around.filter(|id| !by_id.contains_key(id)) {
            by_id.insert(id, folders.len());
            folders.push(stays(id, BTreeSet::new(), BTreeMap::new()));
            around = now[&id].parent;
        }
    }
    for folder in &mut folders {
        folder.parent = match (&folder.key, folder.id) {
            (Some(key), _) => parents[key.as_str()].map(|parent| by_key[parent]),
            (None, Some(id)) => now[&id].parent.map(|parent| by_id[&parent]),
            (None, None) => None,
        };
    }

    // A planned folder with the name and place of one that stays goes into that one.
    let mut gone: BTreeMap<usize, usize> = BTreeMap::new();
    let same = |folders: &[Folder], gone: &BTreeMap<usize, usize>| {
        let mut left =
            (0..folders.len()).filter(|i| folders[*i].key.is_some() && !gone.contains_key(i));
        left.find_map(|i| {
            let there = |f: &Folder| {
                f.key.is_none()
                    && f.parent == folders[i].parent
                    && f.name.to_lowercase() == folders[i].name.to_lowercase()
            };
            Some((i, folders.iter().position(there)?))
        })
    };
    while let Some((planned, there)) = same(&folders, &gone) {
        gone.insert(planned, there);
        let from = std::mem::take(&mut folders[planned].from);
        folders[there].from.extend(from);
        for (post, by) in std::mem::take(&mut folders[planned].posts) {
            join(&mut folders[there].posts, post, &by);
        }
        for folder in folders.iter_mut().filter(|f| f.parent == Some(planned)) {
            folder.parent = Some(there);
        }
    }
    // Two that stay can meet when the folders around them were merged.
    let staying: Vec<usize> = (0..folders.len())
        .filter(|i| folders[*i].key.is_none())
        .collect();
    for at in staying {
        let taken = |name: &str, mut others: std::ops::Range<usize>| {
            others.any(|i| {
                i != at
                    && !gone.contains_key(&i)
                    && folders[i].parent == folders[at].parent
                    && folders[i].name == name
            })
        };
        let name = folders[at].name.clone();
        if taken(&name, 0..at) {
            let free = (2..).map(|number| format!("{name} {number}"));
            let free = free.into_iter().find(|name| !taken(name, 0..folders.len()));
            folders[at].name = free.unwrap_or(name);
        }
    }

    // In the order of the sidebar, without the ones that went into another. A folder that goes elsewhere loses its position.
    let rank = |at: usize| {
        let folder = &folders[at];
        let position = folder.id.and_then(|id| {
            let parent = match folder.parent {
                Some(parent) => Some(folders[parent].id?),
                None => None,
            };
            now[&id].position.filter(|_| now[&id].parent == parent)
        });
        db::rank(position, &folder.name)
    };
    let path = |at: usize| {
        let mut path: Vec<_> = std::iter::successors(Some(at), |at| folders[*at].parent)
            .map(rank)
            .collect();
        path.reverse();
        path
    };
    let mut order: Vec<usize> = (0..folders.len())
        .filter(|i| !gone.contains_key(i))
        .collect();
    order.sort_by_cached_key(|at| path(*at));
    let new: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(new, old)| (*old, new))
        .collect();
    let place = |old: usize| new[gone.get(&old).unwrap_or(&old)];
    let homes = now
        .keys()
        .map(|id| {
            (
                *id,
                place(
                    homes
                        .get(id)
                        .map_or_else(|| by_id[id], |home| by_key[home.to.as_str()]),
                ),
            )
        })
        .collect();
    let folders = order
        .iter()
        .map(|old| Folder {
            parent: folders[*old].parent.map(place),
            ..folders[*old].clone()
        })
        .collect();
    Outcome { folders, homes }
}

/// The folders of a section as they are now.
pub fn present(conn: &Connection, section: Section) -> Result<BTreeMap<i64, Present>> {
    let positions = db::positions(conn)?;
    let mut found: BTreeMap<i64, Present> = db::group_rows(conn)?
        .into_iter()
        .filter(|g| g.4 == section.name())
        .map(|(id, name, parent, icon, _)| {
            (
                id,
                Present {
                    name,
                    parent,
                    icon,
                    posts: BTreeMap::new(),
                    position: positions.get(&id).copied(),
                },
            )
        })
        .collect();
    let sql = "SELECT group_id, post_id, placed_by FROM membership";
    let placed: Vec<(i64, i64, String)> =
        db::rows(conn, sql, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    for (group, post, by) in placed {
        if let Some(folder) = found.get_mut(&group) {
            folder.posts.insert(post, by);
        }
    }
    Ok(found)
}

const NO_PLAN: &str = "There is no plan for these folders.";

fn stored(conn: &Connection, section: Section) -> Result<Option<Stored>> {
    let sql = "SELECT state, note, reason, plan, sorted, choices FROM plans WHERE section = ?";
    type Row = (
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
    );
    let row: Option<Row> = conn
        .query_row(sql, [section.name()], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .optional()?;
    let Some((state, note, reason, plan, sorted, choices)) = row else {
        return Ok(None);
    };
    Ok(Some(Stored {
        state: serde_json::from_value(state.into())?,
        note,
        reason,
        plan: plan.map(|p| serde_json::from_str(&p)).transpose()?,
        sorted: serde_json::from_str(&sorted)?,
        choices: serde_json::from_str(&choices)?,
    }))
}

fn planned(conn: &Connection, section: Section) -> Result<(State, Outcome)> {
    let stored = stored(conn, section)?.ok_or(NO_PLAN)?;
    let plan = stored.plan.ok_or(NO_PLAN)?;
    let now = present(conn, section)?;
    Ok((
        stored.state,
        outcome(&now, &plan, &stored.sorted, &stored.choices),
    ))
}

impl Db {
    /// Starts over: the former plan of the section is gone.
    pub fn start_plan(&self, section: Section, note: &str) -> Result<()> {
        let sql = "INSERT OR REPLACE INTO plans (section, state, note) VALUES (?, ?, ?)";
        self.conn
            .execute(sql, [section.name(), State::Planning.name(), note])?;
        Ok(())
    }

    /// Replaces the plan of the section. The posts of its folders marked for it are still to be sorted. That it covers every
    /// folder was checked with the folders it was asked for, because others can be made while AI answers.
    pub fn save_plan(&self, section: Section, note: &str, plan: &Plan) -> Result<()> {
        let covered = plan.folders.iter().map(|h| h.id).collect();
        if let [first, ..] = &faults(plan, &covered)[..] {
            return Err(first.clone().into());
        }
        self.start_plan(section, note)?;
        self.set_plan(section, "plan", &serde_json::to_string(plan)?)
    }

    /// A run that was going on when the app closed can be continued like one that failed.
    pub fn interrupted_plans(&self) -> Result<()> {
        let sql = "UPDATE plans SET state = 'failed', reason = ? WHERE state = 'planning'";
        let reason = "The app was closed before the plan was ready.";
        self.conn.execute(sql, [reason])?;
        Ok(())
    }

    pub fn save_sorted(&self, section: Section, sorted: &[Sorted]) -> Result<()> {
        self.set_plan(section, "sorted", &serde_json::to_string(sorted)?)
    }

    pub fn plan_state(&self, section: Section, state: State, reason: Option<&str>) -> Result<()> {
        let sql = "UPDATE plans SET state = ?, reason = ? WHERE section = ?";
        match self
            .conn
            .execute(sql, params![state.name(), reason, section.name()])?
        {
            0 => Err(NO_PLAN.into()),
            _ => Ok(()),
        }
    }

    fn set_plan(&self, section: Section, column: &str, value: &str) -> Result<()> {
        let sql = format!("UPDATE plans SET {column} = ? WHERE section = ?");
        match self.conn.execute(&sql, [value, section.name()])? {
            0 => Err(NO_PLAN.into()),
            _ => Ok(()),
        }
    }

    pub fn tidy_plan(&self, section: Section) -> Result<Option<Stored>> {
        stored(&self.conn, section)
    }

    /// Keeps the owner's choices until the plan is applied or replaced.
    pub fn choose(&self, section: Section, choices: &Choices) -> Result<()> {
        let plan = self
            .tidy_plan(section)?
            .and_then(|s| s.plan)
            .ok_or(NO_PLAN)?;
        let mut names = HashSet::new();
        for planned in &plan.tree {
            let name = choices
                .names
                .get(&planned.key)
                .unwrap_or(&planned.name)
                .trim();
            if !fits_as_name(name) {
                return Err(format!(
                    "A folder needs a name of up to {NAME} characters, without \" / \"."
                )
                .into());
            }
            if !names.insert((&planned.parent, name.to_lowercase())) {
                return Err(format!("The plan already has a folder named {name} there.").into());
            }
        }
        self.set_plan(section, "choices", &serde_json::to_string(choices)?)
    }

    /// The new tree as it would be if the plan were applied now.
    pub fn preview(&self, section: Section) -> Result<Outcome> {
        Ok(planned(&self.conn, section)?.1)
    }

    /// Applies the plan as one change that can be undone, after a copy of the database.
    pub fn tidy(&mut self, section: Section) -> Result<()> {
        if self
            .tidy_plan(section)?
            .is_none_or(|s| s.state != State::Ready)
        {
            return Err(NO_PLAN.into());
        }
        db::back_up_before_tidy(&self.conn)?;
        let label = format!("Tidied the folders of {}", section.name());
        self.edit_with(&label, Some(section), |tx| {
            let (state, outcome) = planned(tx, section)?;
            if state != State::Ready {
                return Err(NO_PLAN.into());
            }
            tx.execute(
                "UPDATE plans SET state = ? WHERE section = ?",
                [State::Applied.name(), section.name()],
            )?;
            Ok(((), write(tx, section, &outcome)?))
        })
    }
}

/// A folder as the review draws it.
#[derive(Debug, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub folder: Folder,
    /// Posts in it and in every folder inside it, each counted once.
    pub count: usize,
}

/// A post that the plan sorts, whether or not the owner unticked it.
#[derive(Debug, Serialize)]
pub struct Moved {
    pub folder: i64,
    pub post: i64,
    pub to: String,
    pub by_owner: bool,
    pub creator: String,
    pub caption: String,
}

/// Everything the review shows.
#[derive(Debug, Serialize)]
pub struct View {
    pub state: State,
    pub reason: Option<String>,
    pub choices: Choices,
    pub before: Vec<Row>,
    pub after: Vec<Row>,
    /// For each existing folder its place in `after`.
    pub homes: BTreeMap<i64, usize>,
    pub sorted: Vec<Moved>,
    pub misses: Vec<String>,
}

/// What a run would cover, for the owner to know before it starts.
#[derive(Debug, PartialEq, Serialize)]
pub struct Size {
    pub folders: usize,
    pub posts: usize,
    pub at_most: usize,
}

fn rows(folders: Vec<Folder>) -> Vec<Row> {
    let mut inside: Vec<HashSet<i64>> = vec![HashSet::new(); folders.len()];
    for (at, folder) in folders.iter().enumerate() {
        for holder in std::iter::successors(Some(at), |at| folders[*at].parent) {
            inside[holder].extend(folder.posts.keys());
        }
    }
    let counted = folders.into_iter().zip(inside);
    counted
        .map(|(folder, inside)| Row {
            folder,
            count: inside.len(),
        })
        .collect()
}

impl Db {
    pub fn tidy_size(&self, section: Section) -> Result<Size> {
        let now = present(&self.conn, section)?;
        let posts: BTreeSet<&i64> = now.values().flat_map(|f| f.posts.keys()).collect();
        Ok(Size {
            folders: now.len(),
            posts: posts.len(),
            at_most: crate::planning::at_most(&now),
        })
    }

    /// What each post is about: a runbook goes by its title, summary and topics, not by the caption of its reel.
    pub fn subjects(&self, section: Section) -> Result<HashMap<i64, db::Post>> {
        let posts = self.posts(&db::Filter::default())?;
        let mut posts: HashMap<i64, db::Post> = posts.into_iter().map(|p| (p.id, p)).collect();
        if section == Section::Runbooks {
            for runbook in self.runbooks("", None)? {
                if let Some(post) = posts.get_mut(&runbook.id) {
                    post.caption = format!("{}\n{}", runbook.title, runbook.summary);
                    post.hashtags = runbook.topics.join(" ");
                }
            }
        }
        Ok(posts)
    }

    pub fn tidy_view(&self, section: Section) -> Result<View> {
        let stored = self.tidy_plan(section)?.ok_or(NO_PLAN)?;
        let plan = stored.plan.ok_or(NO_PLAN)?;
        let now = present(&self.conn, section)?;
        let Outcome { folders, homes } = outcome(&now, &plan, &stored.sorted, &stored.choices);
        let misses = misses(&folders, &HashSet::new());
        let same = outcome(&now, &Plan::default(), &[], &Choices::default());
        let posts = self.subjects(section)?;
        let moved = |(folder, post, to): Sorted| {
            let by = now.get(&folder)?.posts.get(&post)?;
            let known = posts.get(&post)?;
            Some(Moved {
                folder,
                post,
                to: to?,
                by_owner: by == "owner",
                creator: known.creator.clone(),
                caption: known.caption.chars().take(200).collect(),
            })
        };
        Ok(View {
            state: stored.state,
            reason: stored.reason,
            choices: stored.choices,
            before: rows(same.folders),
            after: rows(folders),
            homes,
            sorted: stored.sorted.into_iter().filter_map(moved).collect(),
            misses,
        })
    }

    /// Puts a finished or failed plan aside, from where `restore_plan` brings it back.
    pub fn discard_plan(&self, section: Section) -> Result<()> {
        let sql = "UPDATE plans SET state = 'discarded' WHERE section = ? AND state IN ('ready', 'failed')";
        match self.conn.execute(sql, [section.name()])? {
            0 => Err(NO_PLAN.into()),
            _ => Ok(()),
        }
    }

    pub fn restore_plan(&self, section: Section) -> Result<()> {
        // Only a failed one has a reason.
        let sql = "UPDATE plans SET state = iif(reason IS NULL, 'ready', 'failed')
                   WHERE section = ? AND state = 'discarded'";
        match self.conn.execute(sql, [section.name()])? {
            0 => Err(NO_PLAN.into()),
            _ => Ok(()),
        }
    }
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Planning => "planning",
            State::Ready => "ready",
            State::Failed => "failed",
            State::Discarded => "discarded",
            State::Applied => "applied",
        }
    }
}

/// Makes the folders of a section as in `outcome`. Returns the folder that took over each former one.
fn write(tx: &Transaction, section: Section, outcome: &Outcome) -> Result<HashMap<i64, i64>> {
    let mut next = db::unused_group_id(tx)?..;
    let ids: Vec<i64> = outcome
        .folders
        .iter()
        .filter_map(|f| f.id.or_else(|| next.next()))
        .collect();
    let heirs: HashMap<i64, i64> = outcome
        .homes
        .iter()
        .map(|(id, at)| (*id, ids[*at]))
        .collect();
    let links: Vec<(i64, i64)> = db::rows(
        tx,
        "SELECT id, group_id FROM folders WHERE group_id IS NOT NULL",
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let waiting: Vec<(i64, i64, i64)> = db::rows(
        tx,
        "SELECT id, post_id, from_group FROM proposals WHERE post_id IS NOT NULL AND from_group IS NOT NULL",
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    tx.execute(
        "DELETE FROM membership WHERE group_id IN (SELECT id FROM groups WHERE section = ?)",
        [section.name()],
    )?;
    // Out of the way first, because folders can swap names.
    tx.execute(
        "UPDATE groups SET name = char(1) || id WHERE section = ?",
        [section.name()],
    )?;
    for (folder, id) in outcome.folders.iter().zip(&ids) {
        let parent = folder.parent.map(|at| ids[at]);
        tx.execute(
            "INSERT INTO groups (id, name, parent_id, icon, section) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, parent_id = excluded.parent_id,
               position = iif(parent_id IS excluded.parent_id, position, NULL)",
            params![id, folder.name, parent, folder.icon, section.name()],
        )?;
        for (post, by) in &folder.posts {
            tx.execute(
                "INSERT INTO membership VALUES (?, ?, ?)",
                params![post, id, by],
            )?;
        }
    }
    for (link, group) in links {
        if let Some(heir) = heirs.get(&group) {
            tx.execute(
                "UPDATE folders SET group_id = ? WHERE id = ?",
                [*heir, link],
            )?;
        }
    }
    for (proposal, post, from) in waiting {
        let landed = |f: &Folder| f.from.contains(&from) && f.posts.contains_key(&post);
        let landed = outcome.folders.iter().position(landed).map(|at| ids[at]);
        if let Some(heir) = landed.or_else(|| heirs.get(&from).copied()) {
            tx.execute(
                "UPDATE proposals SET from_group = ? WHERE id = ?",
                [heir, proposal],
            )?;
        }
    }
    let left: HashSet<i64> = ids.into_iter().collect();
    for id in outcome.homes.keys().filter(|id| !left.contains(id)) {
        tx.execute("DELETE FROM groups WHERE id = ?", [id])?;
    }
    Ok(heirs)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_dir;

    type Tree = Vec<(String, Vec<i64>)>;
    type Expected<'a> = &'a [(&'a str, &'a [i64])];

    /// Folders by path with their posts. They get the ids 1, 2, 3 and so on.
    fn library(name: &str, folders: &[(&str, &[i64])]) -> Db {
        let dir = test_dir(&format!("tidy-{name}"));
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        for (path, posts) in folders {
            let (parent, name) = path
                .rsplit_once(" / ")
                .map_or((None, *path), |(p, n)| (Some(p), n));
            let parent = parent.map(|p| folder(&db, p));
            let id = db.create_group(name, parent, Section::Posts).unwrap();
            for post in *posts {
                add(&db, *post, id, "import");
            }
        }
        db
    }

    fn add(db: &Db, post: i64, folder: i64, by: &str) {
        let sql = "INSERT OR IGNORE INTO posts VALUES (?1, 'P' || ?1, '', 'video', '', '', '', 0, 1, 0, 0)";
        db.conn.execute(sql, [post]).unwrap();
        let sql = "INSERT OR REPLACE INTO membership VALUES (?, ?, ?)";
        db.conn.execute(sql, params![post, folder, by]).unwrap();
    }

    fn folder(db: &Db, path: &str) -> i64 {
        let groups = db.groups(Section::Posts).unwrap();
        groups.iter().find(|g| g.path == path).unwrap().id
    }

    pub fn plan(tree: &[(&str, &str, &str)], folders: &[(i64, &str, &[&str])]) -> Plan {
        let tree = tree.iter().map(|(key, name, parent)| Planned {
            key: key.to_string(),
            name: name.to_string(),
            parent: Some(parent.to_string()).filter(|p| !p.is_empty()),
        });
        let folders = folders.iter().map(|(id, to, sort)| Home {
            id: *id,
            to: to.to_string(),
            sort: sort.iter().map(ToString::to_string).collect(),
        });
        Plan {
            tree: tree.collect(),
            folders: folders.collect(),
        }
    }

    fn now(db: &Db) -> Tree {
        let present = present(&db.conn, Section::Posts).unwrap();
        let groups = db.groups(Section::Posts).unwrap();
        groups
            .into_iter()
            .map(|g| (g.path, present[&g.id].posts.keys().copied().collect()))
            .collect()
    }

    /// The preview in the form of `now`.
    fn shown(db: &Db) -> Tree {
        let folders = db.preview(Section::Posts).unwrap().folders;
        let path = |at: usize| {
            let (mut path, mut at) = (folders[at].name.clone(), folders[at].parent);
            while let Some(parent) = at {
                path = format!("{} / {path}", folders[parent].name);
                at = folders[parent].parent;
            }
            path
        };
        (0..folders.len())
            .map(|i| (path(i), folders[i].posts.keys().copied().collect()))
            .collect()
    }

    fn tree(expected: &[(&str, &[i64])]) -> Tree {
        expected
            .iter()
            .map(|(path, posts)| (path.to_string(), posts.to_vec()))
            .collect()
    }

    /// Stores the plan and checks that the review shows `expected`, that applying makes it, and that one undo takes it back.
    fn check(
        db: &mut Db,
        plan: &Plan,
        sorted: &[Sorted],
        choices: &Choices,
        expected: &[(&str, &[i64])],
    ) {
        db.save_plan(Section::Posts, "", plan).unwrap();
        db.save_sorted(Section::Posts, sorted).unwrap();
        db.choose(Section::Posts, choices).unwrap();
        db.plan_state(Section::Posts, State::Ready, None).unwrap();
        let before = now(db);
        assert_eq!(shown(db), tree(expected), "shown");
        db.tidy(Section::Posts).unwrap();
        assert_eq!(now(db), tree(expected), "applied");
        db.undo().unwrap();
        assert_eq!(now(db), before, "undone");
        assert_eq!(
            db.tidy_plan(Section::Posts).unwrap().unwrap().state,
            State::Ready
        );
        db.tidy(Section::Posts).unwrap();
    }

    fn keep(folders: &[i64], posts: &[(i64, i64)]) -> Choices {
        Choices {
            folders: folders.iter().copied().collect(),
            posts: posts.iter().copied().collect(),
            ..Choices::default()
        }
    }

    fn to(folder: i64, post: i64, key: &str) -> Sorted {
        (folder, post, Some(key.to_string()))
    }

    #[test]
    fn a_good_plan_has_no_faults_and_each_bad_one_names_its_fault() {
        let known = BTreeSet::from([1, 2]);
        let two: &[(i64, &str, &[&str])] = &[(1, "a", &[]), (2, "b", &["a"])];
        let good: &[(&str, &str, &str)] = &[("a", "Outdoors", ""), ("b", "Surf", "a")];
        assert_eq!(faults(&plan(good, two), &known), Vec::<String>::new());
        let long = "x".repeat(61);
        type Case<'a> = (
            &'a str,
            &'a [(&'a str, &'a str, &'a str)],
            &'a [(i64, &'a str, &'a [&'a str])],
        );
        let cases: &[Case] = &[
            ("Folder 2 has no home", good, &[(1, "a", &[])]),
            (
                "Folder 1 has 2 homes",
                good,
                &[(1, "a", &[]), (1, "b", &[]), (2, "b", &[])],
            ),
            (
                "Folder 9 does not exist",
                good,
                &[(1, "a", &[]), (2, "b", &[]), (9, "b", &[])],
            ),
            (
                "Folder 2 goes to \"z\"",
                good,
                &[(1, "a", &[]), (2, "z", &[])],
            ),
            (
                "Folder 2 goes to \"y\"",
                good,
                &[(1, "a", &[]), (2, "b", &["y"])],
            ),
            (
                "\"b\" is inside \"z\"",
                &[("a", "Outdoors", ""), ("b", "Surf", "z")],
                two,
            ),
            (
                "\"a\" is inside itself",
                &[("a", "Outdoors", "b"), ("b", "Surf", "a")],
                two,
            ),
            (
                "\"a\" is used twice",
                &[("a", "Outdoors", ""), ("a", "Sea", ""), ("b", "Surf", "")],
                two,
            ),
            (
                "Two folders named \"surf\"",
                &[("a", "Surf", ""), ("b", "surf", "")],
                two,
            ),
            (
                "\"b\" needs a name",
                &[("a", "Outdoors", ""), ("b", " ", "a")],
                two,
            ),
            (
                "\"b\" needs a name",
                &[("a", "Outdoors", ""), ("b", "Sea / Surf", "a")],
                two,
            ),
            (
                "\"b\" needs a name",
                &[("a", "Outdoors", ""), ("b", &long, "a")],
                two,
            ),
        ];
        for (fault, tree, folders) in cases {
            let found = faults(&plan(tree, folders), &known);
            assert!(
                found.iter().any(|f| f.starts_with(fault)),
                "{fault}: {found:?}"
            );
        }
    }

    #[test]
    fn a_plan_with_faults_is_not_stored() {
        let db = library("faulty", &[("Hikes", &[1]), ("Surf", &[2])]);
        assert!(
            db.save_plan(
                Section::Posts,
                "",
                &plan(&[("a", "Outdoors", "")], &[(1, "b", &[]), (2, "a", &[])])
            )
            .is_err()
        );
        assert!(db.tidy_plan(Section::Posts).unwrap().is_none());
    }

    #[test]
    fn names_what_makes_a_tree_hard_to_follow() {
        let folder = |name: &str, parent: Option<usize>, posts: std::ops::Range<i64>| Folder {
            id: None,
            key: Some(name.to_lowercase()),
            name: name.to_string(),
            parent,
            icon: None,
            from: BTreeSet::new(),
            posts: posts.map(|p| (p, "ai".to_string())).collect(),
        };
        let mut folders = vec![
            folder("One", None, 0..0),
            folder("Two", Some(0), 0..0),
            folder("Three", Some(1), 0..4),
        ];
        let none = HashSet::new();
        assert_eq!(misses(&folders, &none), Vec::<String>::new());
        folders.push(folder("Four", Some(2), 0..4));
        folders.push(folder("Small", None, 0..3));
        folders.push(folder("Empty", None, 0..0));
        folders.push(folder("Misc", None, 0..9));
        let found = misses(&folders, &none);
        let expected = [
            "Four is on level 4, below the 3 that are easy to follow.",
            "Small has 3 posts, fewer than 4.",
            "Empty has no posts.",
            "Misc says nothing about what is in it.",
        ];
        assert_eq!(found, expected);
        assert_eq!(
            misses(&folders, &HashSet::from(["small", "empty"])).len(),
            2
        );
        folders.extend((0..9).map(|i| folder(&format!("Top {i}"), None, 0..4)));
        assert_eq!(
            misses(&folders, &none)[0],
            "13 folders are at the top level, more than 12."
        );
    }

    #[test]
    fn merges_nests_and_renames() {
        let mut db = library(
            "merge",
            &[
                ("Hikes", &[1, 2, 3]),
                ("Hiking things", &[3, 4]),
                ("Surf", &[5]),
                ("Old", &[]),
            ],
        );
        let tree = [
            ("out", "Outdoors", ""),
            ("hike", "Hiking", "out"),
            ("surf", "Surf", "out"),
        ];
        let homes: [(i64, &str, &[&str]); 4] = [
            (1, "hike", &[]),
            (2, "hike", &[]),
            (3, "surf", &[]),
            (4, "surf", &[]),
        ];
        let expected: &[(&str, &[i64])] = &[
            ("Outdoors", &[]),
            ("Outdoors / Hiking", &[1, 2, 3, 4]),
            ("Outdoors / Surf", &[5]),
        ];
        check(
            &mut db,
            &plan(&tree, &homes),
            &[],
            &Choices::default(),
            expected,
        );
        assert_eq!(
            folder(&db, "Outdoors / Hiking"),
            1,
            "the largest one keeps its id"
        );
        assert_eq!(folder(&db, "Outdoors / Surf"), 3);
    }

    #[test]
    fn a_merge_remembers_that_the_owner_placed_a_post_in_either_folder() {
        let mut db = library("marks", &[("Hikes", &[1, 2]), ("Walks", &[1, 2])]);
        add(&db, 1, 1, "owner");
        add(&db, 2, 2, "owner");
        let all = plan(
            &[("out", "Outdoors", "")],
            &[(1, "out", &[]), (2, "out", &[])],
        );
        check(
            &mut db,
            &all,
            &[],
            &Choices::default(),
            &[("Outdoors", &[1, 2])],
        );
        let marks: Vec<String> =
            db::rows(&db.conn, "SELECT placed_by FROM membership", |r| r.get(0)).unwrap();
        assert_eq!(marks, ["owner", "owner"]);
    }

    #[test]
    fn folders_can_swap_names_and_places() {
        let mut db = library("swap", &[("A", &[1]), ("A / B", &[2]), ("C", &[3])]);
        let swapped = plan(
            &[("b", "A", "a"), ("a", "B", ""), ("c", "D", "b")],
            &[(1, "b", &[]), (2, "a", &[]), (3, "c", &[])],
        );
        check(
            &mut db,
            &swapped,
            &[],
            &Choices::default(),
            &[("B", &[2]), ("B / A", &[1]), ("B / A / D", &[3])],
        );
    }

    #[test]
    fn splits_a_large_folder_and_unpacks_a_mixed_one() {
        let mut db = library(
            "split",
            &[
                ("Code", &[1, 2, 3, 4, 5]),
                ("Mixed", &[6, 7, 8]),
                ("Food", &[9]),
            ],
        );
        add(&db, 2, 1, "owner");
        add(&db, 5, 1, "owner");
        let split = plan(
            &[
                ("code", "Code", ""),
                ("git", "Git", "code"),
                ("ai", "AI", "code"),
                ("food", "Food", ""),
            ],
            &[
                (1, "code", &["git", "ai"]),
                (2, "food", &["ai", "food"]),
                (3, "food", &[]),
            ],
        );
        let sorted = [
            to(1, 1, "git"),
            to(1, 2, "git"),
            to(1, 3, "ai"),
            (1, 4, None),
            to(2, 6, "ai"),
            to(2, 7, "food"),
        ];
        let expected: &[(&str, &[i64])] = &[
            ("Code", &[4, 5]),
            ("Code / AI", &[3, 6]),
            ("Code / Git", &[1, 2]),
            ("Food", &[7, 8, 9]),
        ];
        check(&mut db, &split, &sorted, &Choices::default(), expected);
        let placed = |post: i64| -> String {
            db.conn
                .query_row(
                    "SELECT placed_by FROM membership WHERE post_id = ?",
                    [post],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!(
            [2, 5, 4, 9].map(placed),
            ["ai", "owner", "import", "import"]
        );
    }

    #[test]
    fn unticked_folders_keep_their_name_place_and_posts() {
        let folders: &[(&str, &[i64])] = &[
            ("Home", &[1]),
            ("Gifts", &[2]),
            ("Trips", &[3]),
            ("Trips / Rome", &[4]),
        ];
        let tree = [("home", "House", ""), ("out", "Outdoors", "")];
        let homes: [(i64, &str, &[&str]); 4] = [
            (1, "home", &[]),
            (2, "home", &[]),
            (3, "out", &[]),
            (4, "out", &[]),
        ];
        let all = plan(&tree, &homes);
        let cases: &[(&[i64], Expected)] = &[
            (
                &[2],
                &[("Gifts", &[2]), ("House", &[1]), ("Outdoors", &[3, 4])],
            ),
            // Rome keeps its parent, which the plan renames.
            (
                &[4],
                &[
                    ("House", &[1, 2]),
                    ("Outdoors", &[3]),
                    ("Outdoors / Rome", &[4]),
                ],
            ),
            // Nothing is left to go into Outdoors, so it is not made.
            (
                &[3, 4],
                &[("House", &[1, 2]), ("Trips", &[3]), ("Trips / Rome", &[4])],
            ),
            (
                &[1, 2, 3, 4],
                &[
                    ("Gifts", &[2]),
                    ("Home", &[1]),
                    ("Trips", &[3]),
                    ("Trips / Rome", &[4]),
                ],
            ),
        ];
        for (at, (kept, expected)) in cases.iter().enumerate() {
            let mut db = library(&format!("untick-{at}"), folders);
            check(&mut db, &all, &[], &keep(kept, &[]), expected);
        }
    }

    #[test]
    fn a_folder_that_goes_stays_while_it_holds_an_unticked_one() {
        let mut db = library(
            "shell",
            &[
                ("Trips", &[1]),
                ("Trips / Europe", &[2]),
                ("Trips / Europe / Rome", &[3]),
                ("Hikes", &[4, 5]),
            ],
        );
        let all = plan(
            &[("out", "Outdoors", ""), ("hike", "Hiking", "out")],
            &[
                (1, "hike", &[]),
                (2, "hike", &[]),
                (3, "hike", &[]),
                (4, "hike", &[]),
            ],
        );
        // Europe becomes Hiking, because that keeps Rome in place without an empty folder.
        check(
            &mut db,
            &all,
            &[],
            &keep(&[3], &[]),
            &[
                ("Outdoors", &[]),
                ("Outdoors / Hiking", &[1, 2, 4, 5]),
                ("Outdoors / Hiking / Rome", &[3]),
            ],
        );
        let mut db = library(
            "shells",
            &[
                ("Trips", &[1]),
                ("Trips / Rome", &[3]),
                ("Hikes", &[4]),
                ("Hikes / Alps", &[5]),
            ],
        );
        let all = plan(
            &[("out", "Outdoors", "")],
            &[
                (1, "out", &[]),
                (2, "out", &[]),
                (3, "out", &[]),
                (4, "out", &[]),
            ],
        );
        let expected: &[(&str, &[i64])] = &[
            ("Hikes", &[]),
            ("Hikes / Alps", &[5]),
            ("Outdoors", &[1, 4]),
            ("Outdoors / Rome", &[3]),
        ];
        check(&mut db, &all, &[], &keep(&[2, 4], &[]), expected);
    }

    #[test]
    fn others_still_go_into_an_unticked_folder_of_that_name() {
        let mut db = library("adopt", &[("Home", &[1]), ("Gifts", &[2, 3])]);
        let all = plan(
            &[("home", "home", "")],
            &[(1, "home", &[]), (2, "home", &[])],
        );
        check(
            &mut db,
            &all,
            &[],
            &keep(&[1], &[]),
            &[("Home", &[1, 2, 3])],
        );
        let mut db = library(
            "number",
            &[
                ("Home", &[1]),
                ("Trips", &[2]),
                ("Trips / Rome", &[3]),
                ("Gifts", &[4]),
            ],
        );
        let all = plan(
            &[("x", "Trips", ""), ("y", "House", "")],
            &[(1, "x", &[]), (2, "y", &[]), (3, "y", &[]), (4, "y", &[])],
        );
        let expected: &[(&str, &[i64])] =
            &[("House", &[2, 4]), ("House / Rome", &[3]), ("Trips", &[1])];
        check(&mut db, &all, &[], &keep(&[3], &[]), expected);
    }

    #[test]
    fn unticked_posts_go_with_their_folder_and_names_can_change() {
        let mut db = library("posts", &[("Code", &[1, 2, 3])]);
        let split = plan(
            &[("code", "Code", ""), ("git", "Git", "code")],
            &[(1, "code", &["git"])],
        );
        let sorted = [to(1, 1, "git"), to(1, 2, "git")];
        let mut choices = keep(&[], &[(1, 2)]);
        choices.names.insert("git".into(), " Versions ".into());
        check(
            &mut db,
            &split,
            &sorted,
            &choices,
            &[("Code", &[2, 3]), ("Code / Versions", &[1])],
        );
        for name in ["", "a / b", &"x".repeat(61)] {
            choices.names.insert("git".into(), name.into());
            assert!(db.choose(Section::Posts, &choices).is_err(), "{name}");
        }
    }

    #[test]
    fn a_plan_survives_changes_to_the_library() {
        let mut db = library(
            "drift",
            &[
                ("Hikes", &[1]),
                ("Walks", &[2]),
                ("Surf", &[3]),
                ("Code", &[4, 5]),
            ],
        );
        let all = plan(
            &[
                ("out", "Outdoors", ""),
                ("code", "Code", ""),
                ("git", "Git", "code"),
                ("sea", "Sea", ""),
            ],
            &[
                (1, "out", &[]),
                (2, "out", &[]),
                (3, "sea", &[]),
                (4, "code", &["git"]),
            ],
        );
        db.save_plan(Section::Posts, "", &all).unwrap();
        add(&db, 6, 2, "import");
        add(&db, 7, 4, "import");
        db.delete_group(3).unwrap();
        let new = db.create_group("New", Some(2), Section::Posts).unwrap();
        assert!(new > 4, "the id of a planned folder is not given out again");
        db.place(&[4], &[new], &[], true).unwrap();
        // Post 4 left Code after it was sorted, and post 7 came later.
        let sorted = [to(4, 4, "git"), to(4, 5, "git")];
        let expected: &[(&str, &[i64])] = &[
            ("Code", &[7]),
            ("Code / Git", &[5]),
            ("Outdoors", &[1, 2, 6]),
            ("Outdoors / New", &[4]),
        ];
        let before = now(&db);
        db.save_sorted(Section::Posts, &sorted).unwrap();
        db.plan_state(Section::Posts, State::Ready, None).unwrap();
        assert_eq!(shown(&db), tree(expected));
        db.tidy(Section::Posts).unwrap();
        assert_eq!(now(&db), tree(expected));
        db.undo().unwrap();
        assert_eq!(now(&db), before);
    }

    #[test]
    fn a_folder_made_while_ai_was_planning_does_not_spoil_the_plan() {
        let mut db = library(
            "meanwhile",
            &[("Hikes", &[1]), ("Surf", &[2]), ("New", &[3])],
        );
        // The plan was asked for before New was made, and for a folder 9 that is gone.
        let all = plan(
            &[("out", "Outdoors", "")],
            &[(1, "out", &[]), (2, "out", &[]), (9, "out", &[])],
        );
        check(
            &mut db,
            &all,
            &[],
            &Choices::default(),
            &[("New", &[3]), ("Outdoors", &[1, 2])],
        );
    }

    #[test]
    fn a_new_folder_never_gets_the_id_of_a_deleted_one_that_a_plan_still_names() {
        let mut db = library("ids", &[("Hikes", &[1]), ("Surf", &[2])]);
        let all = plan(
            &[("out", "Outdoors", "")],
            &[(1, "out", &[]), (2, "out", &[])],
        );
        db.save_plan(Section::Posts, "", &all).unwrap();
        db.delete_group(2).unwrap();
        db.conn.execute("DELETE FROM undo", []).unwrap();
        assert!(db.create_group("New", None, Section::Posts).unwrap() > 2);
    }

    #[test]
    fn collections_and_waiting_suggestions_follow() {
        let mut db = library(
            "links",
            &[
                ("Hikes", &[1, 2]),
                ("Walks", &[3]),
                ("Gone", &[]),
                ("Mixed", &[4]),
            ],
        );
        db.conn
            .execute_batch(
                "INSERT INTO folders (name, group_id) SELECT name, id FROM groups ORDER BY id;",
            )
            .unwrap();
        add(&db, 5, 4, "import");
        let place = |post, from, into| db.suggest(post, from, into).unwrap();
        place(3, Some(2), "Walks / Easy");
        place(4, None, "Walks");
        place(5, None, "Hikes");
        let waiting = |db: &Db| -> Vec<String> {
            db.proposals()
                .unwrap()
                .into_iter()
                .map(|p| p.change)
                .collect()
        };
        let before = waiting(&db);
        let all = plan(
            &[("out", "Walks", ""), ("x", "Rest", "out")],
            &[
                (1, "out", &[]),
                (2, "out", &[]),
                (3, "x", &[]),
                (4, "x", &[]),
            ],
        );
        db.save_plan(Section::Posts, "", &all).unwrap();
        db.plan_state(Section::Posts, State::Ready, None).unwrap();
        db.tidy(Section::Posts).unwrap();
        let links: Vec<i64> = db::rows(&db.conn, "SELECT group_id FROM folders ORDER BY id", |r| {
            r.get(0)
        })
        .unwrap();
        let (walks, rest) = (folder(&db, "Walks"), folder(&db, "Walks / Rest"));
        assert_eq!(links, [walks, walks, rest, rest]);
        assert_eq!(
            waiting(&db),
            [
                "Walks → Walks / Easy",
                "Add folder: Walks",
                "Add folder: Walks"
            ]
        );
        db.undo().unwrap();
        assert_eq!(waiting(&db), before);
        db.tidy(Section::Posts).unwrap();
        let dismissed = db.proposals().unwrap()[1].id;
        db.dismiss(&[dismissed]).unwrap();
        db.undo().unwrap();
        assert_eq!(waiting(&db), [before[0].clone(), before[2].clone()]);
    }

    #[test]
    fn a_tidy_needs_a_ready_plan_and_a_backup() {
        let mut db = library("backup", &[("Hikes", &[1])]);
        assert!(db.tidy(Section::Posts).is_err());
        let all = plan(&[("out", "Outdoors", "")], &[(1, "out", &[])]);
        db.save_plan(Section::Posts, "", &all).unwrap();
        assert!(db.tidy(Section::Posts).is_err(), "still planning");
        db.plan_state(Section::Posts, State::Ready, None).unwrap();
        let backup = std::path::PathBuf::from(format!("{}.before-tidy", db.conn.path().unwrap()));
        // A folder in the way makes the backup fail.
        std::fs::create_dir_all(backup.join("full")).unwrap();
        assert!(db.tidy(Section::Posts).is_err());
        assert_eq!(now(&db), tree(&[("Hikes", &[1])]));
        std::fs::remove_dir_all(&backup).unwrap();
        for _ in 0..2 {
            db.tidy(Section::Posts).unwrap();
            assert_eq!(now(&db), tree(&[("Outdoors", &[1])]));
            let copy = Db::open(&backup, backup.parent().unwrap()).unwrap();
            assert_eq!(now(&copy), tree(&[("Hikes", &[1])]));
            db.undo().unwrap();
        }
    }

    /// Any plan without faults, with any choices, on any tree.
    #[test]
    fn no_plan_loses_a_post_a_link_or_an_unticked_folder() {
        let mut state: u64 = 7;
        let mut below = |n: i64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) % n as u64) as i64
        };
        let mut applied = 0;
        for round in 0..400 {
            let mut db = library("random", &[]);
            let mut made: Vec<i64> = Vec::new();
            for _ in 0..1 + below(9) {
                let parent = made.get(below(12) as usize).copied();
                let name = ["A", "B", "C", "a"][below(4) as usize];
                let Ok(id) = db.create_group(name, parent, Section::Posts) else {
                    continue;
                };
                made.push(id);
                if below(3) == 0 {
                    db.order_group(id, parent, None).unwrap();
                }
                for _ in 0..below(5) {
                    add(
                        &db,
                        1 + below(20),
                        id,
                        ["import", "owner"][below(2) as usize],
                    );
                }
            }
            db.conn
                .execute_batch("INSERT INTO folders (name, group_id) SELECT name, id FROM groups;")
                .unwrap();
            let keys: Vec<String> = (0..1 + below(6)).map(|k| format!("k{k}")).collect();
            let mut any = |n: usize| keys[below(n as i64) as usize].clone();
            let tree = (0..keys.len())
                .map(|k| Planned {
                    key: keys[k].clone(),
                    name: ["A", "b", "C", "D"][any(keys.len()).as_bytes()[1] as usize % 4]
                        .to_string(),
                    parent: (k > 0 && any(keys.len()) != "k0").then(|| any(k)),
                })
                .collect();
            let folders = made
                .iter()
                .map(|id| Home {
                    id: *id,
                    to: any(keys.len()),
                    sort: (0..id % 3).map(|_| any(keys.len())).collect(),
                })
                .collect();
            let all = Plan { tree, folders };
            if db.save_plan(Section::Posts, "", &all).is_err() {
                continue;
            }
            let before = present(&db.conn, Section::Posts).unwrap();
            let mut sorted = Vec::new();
            let mut choices = Choices::default();
            for home in &all.folders {
                if below(3) == 0 {
                    choices.folders.insert(home.id);
                }
                for post in before[&home.id].posts.keys() {
                    sorted.push((home.id, *post, home.sort.get(below(3) as usize).cloned()));
                    if below(4) == 0 {
                        choices.posts.insert((home.id, *post));
                    }
                }
            }
            db.save_sorted(Section::Posts, &sorted).unwrap();
            db.choose(Section::Posts, &choices).unwrap();
            db.plan_state(Section::Posts, State::Ready, None).unwrap();
            let (old, expected) = (now(&db), shown(&db));
            db.tidy(Section::Posts)
                .unwrap_or_else(|e| panic!("round {round}: {e}"));
            assert_eq!(now(&db), expected, "round {round}");
            let after = present(&db.conn, Section::Posts).unwrap();
            let filed = |tree: &BTreeMap<i64, Present>| -> BTreeSet<i64> {
                tree.values()
                    .flat_map(|f| f.posts.keys().copied())
                    .collect()
            };
            assert_eq!(filed(&after), filed(&before), "round {round}");
            for id in &choices.folders {
                let (now, then) = (&after[id], &before[id]);
                assert!(now.name.starts_with(&then.name), "round {round}");
                assert!(
                    then.posts.keys().all(|p| now.posts.contains_key(p)),
                    "round {round}"
                );
            }
            let lost = "SELECT count(*) FROM folders WHERE group_id IS NULL OR group_id NOT IN (SELECT id FROM groups)";
            let lost: i64 = db.conn.query_row(lost, [], |r| r.get(0)).unwrap();
            assert_eq!(lost, 0, "round {round}");
            db.undo().unwrap();
            assert_eq!(now(&db), old, "round {round}");
            applied += 1;
        }
        assert!(applied > 100, "only {applied} plans were usable");
    }

    #[test]
    fn a_plan_can_be_shown_put_aside_and_brought_back() {
        let db = library(
            "view",
            &[("Code", &[1, 2]), ("Code / Old", &[2]), ("Food", &[3])],
        );
        add(&db, 2, 1, "owner");
        assert!(db.tidy_view(Section::Posts).is_err());
        assert_eq!(
            db.tidy_size(Section::Posts).unwrap(),
            Size {
                folders: 3,
                posts: 3,
                at_most: 3
            }
        );
        let all = plan(
            &[
                ("code", "Code", ""),
                ("git", "Git", "code"),
                ("food", "Food", ""),
            ],
            &[(1, "code", &["git"]), (2, "git", &[]), (3, "food", &[])],
        );
        db.save_plan(Section::Posts, "", &all).unwrap();
        db.save_sorted(Section::Posts, &[to(1, 2, "git"), (1, 1, None)])
            .unwrap();
        assert!(
            db.discard_plan(Section::Posts).is_err(),
            "it is still running"
        );
        db.plan_state(Section::Posts, State::Ready, None).unwrap();
        let view = db.tidy_view(Section::Posts).unwrap();
        let rows = |rows: &[Row]| -> Vec<(String, usize)> {
            rows.iter()
                .map(|r| (r.folder.name.clone(), r.count))
                .collect()
        };
        let named = |all: &[(&str, usize)]| -> Vec<(String, usize)> {
            all.iter().map(|(n, c)| (n.to_string(), *c)).collect()
        };
        assert_eq!(
            rows(&view.before),
            named(&[("Code", 2), ("Old", 1), ("Food", 1)])
        );
        assert_eq!(
            rows(&view.after),
            named(&[("Code", 2), ("Git", 1), ("Food", 1)])
        );
        assert_eq!(view.homes, BTreeMap::from([(1, 0), (2, 1), (3, 2)]));
        assert_eq!(view.sorted.len(), 1);
        assert!(view.sorted[0].by_owner && view.sorted[0].to == "git");
        assert_eq!(view.misses.len(), 3);

        db.discard_plan(Section::Posts).unwrap();
        assert_eq!(
            db.tidy_plan(Section::Posts).unwrap().unwrap().state,
            State::Discarded
        );
        db.restore_plan(Section::Posts).unwrap();
        assert_eq!(
            db.tidy_plan(Section::Posts).unwrap().unwrap().state,
            State::Ready
        );
        assert!(db.restore_plan(Section::Posts).is_err());
        db.plan_state(Section::Posts, State::Failed, Some("why"))
            .unwrap();
        db.discard_plan(Section::Posts).unwrap();
        db.restore_plan(Section::Posts).unwrap();
        let stored = db.tidy_plan(Section::Posts).unwrap().unwrap();
        assert_eq!(
            (stored.state, stored.reason.as_deref()),
            (State::Failed, Some("why"))
        );
    }

    #[test]
    fn a_tidy_keeps_the_owners_order() {
        let mut db = library(
            "order",
            &[
                ("Art", &[1]),
                ("Food", &[2]),
                ("Surf", &[3]),
                ("Walks", &[4]),
            ],
        );
        db.order_group(3, None, Some(1)).unwrap();
        db.order_group(4, None, Some(2)).unwrap();
        let all = plan(
            &[
                ("art", "Art", ""),
                ("food", "Meals", ""),
                ("new", "Books", ""),
                ("surf", "Surf", ""),
                ("walks", "Walks", "surf"),
            ],
            &[
                (1, "art", &["new"]),
                (2, "food", &[]),
                (3, "surf", &[]),
                (4, "walks", &[]),
            ],
        );
        add(&db, 5, 1, "import");
        check(
            &mut db,
            &all,
            &[to(1, 5, "new")],
            &Choices::default(),
            &[
                ("Surf", &[3]),
                ("Surf / Walks", &[4]),
                ("Art", &[1]),
                ("Meals", &[2]),
                ("Books", &[5]),
            ],
        );
    }

    #[test]
    fn the_other_section_is_left_alone() {
        let mut db = library("sections", &[("Hikes", &[1])]);
        let coding = db.create_group("Coding", None, Section::Runbooks).unwrap();
        add(&db, 1, coding, "import");
        let all = plan(&[("out", "Outdoors", "")], &[(1, "out", &[])]);
        check(
            &mut db,
            &all,
            &[],
            &Choices::default(),
            &[("Outdoors", &[1])],
        );
        assert_eq!(db.groups(Section::Runbooks).unwrap()[0].count, 1);
    }
}
