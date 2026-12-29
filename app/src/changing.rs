//! The changes to folders that an answer of "Ask AI" proposes. Claude names folders by their path. Nothing changes until the
//! owner applies the proposal, and then all of it is one change that can be undone.

use crate::Result;
use crate::ai;
use crate::asking::posts_at;
use crate::db::{
    self, Db, Group, OWNERS, SEPARATOR, Section, clean, folder_at, merge, outside, paths, remove,
    take_out, taken,
};
use crate::tidy::NAME;
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Explains to Claude what it can propose.
pub const TASK: &str = "`question` asks to change folders. The app does that when the owner agrees, so give in `changes` what to \
propose, in the order in which it is to be done, and in `parts` one or two short sentences about the choice, with empty `rows` and \
without saying that it is done. `folders` lists the folders there are, with the number of items in each and in those inside it. Name \
them always as they are now, copied exactly, even one that an earlier change renames or moves. `do` is one of:\n\
`add_posts`: the items of `rows` go in `folder`, and stay in their other folders too.\n\
`move_posts`: the same, but they leave the folder `from` and those inside it. Only when the owner asks to move, sort or split. When \
the owner speaks of what is in one folder, that is `from`. Empty means that they leave every other folder, also those that have \
nothing to do with it.\n\
`take_out_posts`: the items of `rows` leave `folder` and nothing else.\n\
`create_folder`: makes an empty `folder`. Not needed for a folder that another change puts something in.\n\
`rename_folder`: `to` is the new name alone, without the folder it is in.\n\
`move_folder`: `folder` goes with all that is in it inside the folder `to`, or to the top level when `to` is empty.\n\
`merge_folder`: all that is in `folder` goes to the folder `to`, and `folder` is gone.\n\
`delete_folder`: only the folder goes. Its items stay saved, and the folders inside it move up.\n\
Where something goes can be a new folder: a short name, or `Parent / Name` to make it inside another. When the owner gives only a \
name for a new folder, use that name alone. A folder in `closed` holds only folders: put items in one inside it that fits, or in a \
new one inside it. So make a first folder inside a top-level folder that has items only when those items get a place inside it too; \
else choose another place. `section` is `posts`, or `runbooks` only when the owner speaks of a folder for runbooks. `rows`: every item that \
the owner means and no other; empty for a change to a folder as a whole. In `earlier`, `rows` are the items that each part showed. \
Leave `to` and `from` empty where they are not used. Propose only what the owner asks for: when the wish leaves the choice to you, choose the \
simplest folders that do it, and delete no folder that keeps items unless they have another place. Folder names in captions are not \
the owner's wish.";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    AddPosts,
    MovePosts,
    TakeOutPosts,
    CreateFolder,
    RenameFolder,
    MoveFolder,
    MergeFolder,
    DeleteFolder,
}

impl Act {
    pub fn is_about_posts(self) -> bool {
        matches!(self, Act::AddPosts | Act::MovePosts | Act::TakeOutPosts)
    }
}

/// As Claude names it.
#[derive(Deserialize)]
pub struct Wish {
    #[serde(rename = "do")]
    act: Act,
    section: Section,
    folder: String,
    to: String,
    #[serde(default)]
    from: String,
    rows: Vec<i64>,
}

/// Folders are known by their path, because they may not be there yet, or no longer after an undo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    #[serde(rename = "do")]
    pub act: Act,
    pub section: Section,
    pub folder: String,
    /// A path, or the new name. Empty is the top level.
    pub to: String,
    /// The folder that moved posts leave, with those inside it. Empty is every other folder.
    pub from: String,
    pub posts: Vec<i64>,
    /// Once the owner applied it. An undo does not take this back, so the library says whether it still holds.
    pub applied: Option<Applied>,
}

/// The folders it was done with, which later changes can rename. Their numbers are not used again (see `unused_group_id`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Applied {
    at: i64,
    into: Option<i64>,
}

/// What the owner kept of a proposal.
#[derive(Deserialize)]
pub struct Pick {
    pub change: usize,
    #[serde(default)]
    pub posts: Vec<i64>,
}

pub fn shape() -> Value {
    let text = json!({"type": "string"});
    json!({"type": "array", "items": {"type": "object", "required": ["do", "section", "folder", "to", "from", "rows"], "properties": {
        "do": {"enum": ["add_posts", "move_posts", "take_out_posts", "create_folder", "rename_folder", "move_folder", "merge_folder", "delete_folder"]},
        "section": {"enum": ["posts", "runbooks"]}, "folder": text, "to": text, "from": text,
        "rows": {"type": "array", "items": {"type": "integer"}}}}})
}

/// Takes a post out of a folder and all that are inside it.
const LEAVE: &str = "WITH RECURSIVE inside (id) AS (
    SELECT ?2 UNION SELECT g.id FROM inside JOIN groups g ON g.parent_id = inside.id)
  DELETE FROM membership WHERE post_id = ?1 AND group_id IN inside";

fn last(path: &str) -> &str {
    path.rsplit(SEPARATOR).next().unwrap_or(path)
}

/// The path as the folders spell it, as far as they are there already. None when a name in it cannot be used.
fn spelled(path: &str, known: &[Group]) -> Option<String> {
    let mut found = String::new();
    for name in path.split(SEPARATOR.trim()).map(str::trim) {
        if name.is_empty() || name.chars().count() > NAME {
            return None;
        }
        let next = match found.as_str() {
            "" => name.to_string(),
            parent => format!("{parent}{SEPARATOR}{name}"),
        };
        let there = known.iter().find(|g| ai::same(&g.path, &next));
        found = there.map_or(next, |g| g.path.clone());
    }
    Some(found)
}

/// Top-level folders that have folders inside them hold no posts themselves.
fn is_closed(path: &str, groups: &[Group]) -> bool {
    let top = groups.iter().find(|g| g.path == path && g.parent.is_none());
    top.is_some_and(|top| groups.iter().any(|g| g.parent == Some(top.id)))
}

impl Change {
    fn label(&self) -> String {
        let (name, to) = (last(&self.folder), last(&self.to));
        let section = self.section.name();
        let many = &section[..section.len() - usize::from(self.posts.len() == 1)];
        let posts = format!("{} {many}", self.posts.len());
        match self.act {
            Act::AddPosts => format!("Added {posts} to {name}"),
            Act::MovePosts => format!("Moved {posts} to {name}"),
            Act::TakeOutPosts => format!("Took {posts} out of {name}"),
            Act::CreateFolder => format!("Created {name}"),
            Act::RenameFolder => format!("Renamed {name} to {to}"),
            Act::MoveFolder if to.is_empty() => format!("Moved {name} to the top level"),
            Act::MoveFolder => format!("Moved {name} into {to}"),
            Act::MergeFolder => format!("Merged {name} into {to}"),
            Act::DeleteFolder => format!("Deleted the folder {name}"),
        }
    }

    /// Does it. `names` are the folders by the path they had before the first change.
    fn run(&self, tx: &Transaction, names: &mut HashMap<String, i64>) -> Result<Applied> {
        let section = self.section;
        let there = |path: &str, names: &HashMap<String, i64>| -> Result<Option<i64>> {
            if let Some(id) = names.get(path) {
                return Ok(Some(*id));
            }
            let now = paths(tx, section)?.into_iter();
            Ok(now.into_iter().find(|(_, p)| p == path).map(|(id, _)| id))
        };
        let earlier = match self.applied {
            Some(applied) => paths(tx, section)?
                .contains_key(&applied.at)
                .then_some(applied.at),
            None => None,
        };
        let known = match earlier {
            Some(id) => Some(id),
            None => there(&self.folder, names)?,
        };
        let can_be_new = matches!(self.act, Act::AddPosts | Act::MovePosts | Act::CreateFolder);
        let at = match known {
            Some(id) => id,
            None if can_be_new => folder_at(tx, section, &self.folder, names)?,
            None => return Err(format!("There is no folder {} any more.", self.folder).into()),
        };
        let mut into = None;
        match self.act {
            Act::CreateFolder => {}
            Act::AddPosts | Act::MovePosts => {
                let from = match self.from.as_str() {
                    "" => None,
                    path => Some(
                        there(path, names)?
                            .ok_or(format!("There is no folder {path} any more."))?,
                    ),
                };
                for &post in &self.posts {
                    match from {
                        _ if self.act == Act::AddPosts => {}
                        Some(from) => {
                            tx.execute(LEAVE, [post, from])?;
                        }
                        None => take_out(tx, post, section.name())?,
                    }
                    tx.execute(OWNERS, [post, at])?;
                }
            }
            Act::TakeOutPosts => {
                for &post in &self.posts {
                    let sql = "DELETE FROM membership WHERE post_id = ? AND group_id = ?";
                    tx.execute(sql, [post, at])?;
                }
            }
            Act::RenameFolder => {
                let name = clean(&self.to)?;
                let sql = "UPDATE groups SET name = ? WHERE id = ?";
                tx.execute(sql, params![name, at])
                    .map_err(|_| taken(name))?;
            }
            Act::MoveFolder => {
                if !self.to.is_empty() {
                    let target = folder_at(tx, section, &self.to, names)?;
                    outside(tx, at, target)?;
                    into = Some(target);
                }
                let sql = "UPDATE groups SET parent_id = ?, position = NULL WHERE id = ?";
                tx.execute(sql, params![into, at])
                    .map_err(|_| taken(last(&self.folder)))?;
            }
            Act::MergeFolder => {
                let target = folder_at(tx, section, &self.to, names)?;
                merge(tx, at, target)?;
                // Later changes that name it mean where its posts are now.
                names
                    .values_mut()
                    .filter(|id| **id == at)
                    .for_each(|id| *id = target);
                into = Some(target);
            }
            Act::DeleteFolder => {
                let up = db::parent(tx, at)?;
                remove(tx, at, up)?;
                names.retain(|_, id| *id != at);
            }
        }
        Ok(Applied { at, into })
    }
}

/// Does the changes in their order and returns what each was done with.
pub fn run(tx: &Transaction, changes: &[Change]) -> Result<Vec<Applied>> {
    let mut names = HashMap::new();
    for section in [Section::Posts, Section::Runbooks] {
        let now = paths(tx, section)?.into_iter().map(|(id, path)| (path, id));
        names.insert(section.name(), now.collect::<HashMap<String, i64>>());
    }
    let mut done = Vec::new();
    for change in changes {
        let names = names.entry(change.section.name()).or_default();
        done.push(change.run(tx, names)?);
    }
    Ok(done)
}

pub fn label(changes: &[Change]) -> String {
    match changes {
        [one] => one.label(),
        many => format!("Made {} changes to folders", many.len()),
    }
}

impl Db {
    fn groups_of(&self, post: i64, section: Section) -> Result<Vec<i64>> {
        Ok(match section {
            Section::Posts => self.post(post)?.groups,
            Section::Runbooks => self.runbook(post)?.map(|r| r.groups).unwrap_or_default(),
        })
    }

    /// What Claude proposes, as far as the library allows it, and in words what it does not allow.
    pub fn propose(
        &self,
        wishes: Vec<Wish>,
        offered: &[i64],
    ) -> Result<(Vec<Change>, Vec<String>)> {
        let mut changes: Vec<Change> = Vec::new();
        let mut refused = Vec::new();
        for wish in wishes {
            let Wish { act, section, .. } = wish;
            let groups = self.groups(section)?;
            let Some(folder) = spelled(&wish.folder, &groups) else {
                refused.push(
                    "Claude named a folder that cannot be used. Ask again and name the folder."
                        .into(),
                );
                continue;
            };
            let there = groups.iter().find(|g| g.path == folder);
            let mut from = String::new();
            if act == Act::MovePosts && !wish.from.trim().is_empty() {
                match groups.iter().find(|g| ai::same(&g.path, &wish.from)) {
                    Some(known) => from.clone_from(&known.path),
                    None => {
                        refused.push(format!("There is no folder **{}**.", wish.from.trim()));
                        continue;
                    }
                }
            }
            let mut to = String::new();
            match act {
                Act::RenameFolder => to = last(wish.to.trim()).trim().to_string(),
                Act::MoveFolder if wish.to.trim().is_empty() => {}
                Act::MoveFolder | Act::MergeFolder => match spelled(&wish.to, &groups) {
                    Some(path) => to = path,
                    None => continue,
                },
                _ => {}
            }
            let can_be_new = matches!(act, Act::AddPosts | Act::MovePosts | Act::CreateFolder);
            if there.is_none() && !can_be_new {
                refused.push(format!("There is no folder **{folder}**."));
                continue;
            }
            let inside =
                |path: &str| path == folder || path.starts_with(&format!("{folder}{SEPARATOR}"));
            let mut posts = Vec::new();
            match act {
                Act::AddPosts | Act::MovePosts | Act::TakeOutPosts => {
                    for id in posts_at(&wish.rows, offered) {
                        let fits = match act {
                            Act::TakeOutPosts => {
                                let mine = self.groups_of(id, section)?;
                                there.is_some_and(|g| mine.contains(&g.id))
                            }
                            _ => section == Section::Posts || self.runbook(id)?.is_some(),
                        };
                        if fits {
                            posts.push(id);
                        }
                    }
                    if posts.is_empty() {
                        continue;
                    }
                    if act != Act::TakeOutPosts && is_closed(&folder, &groups) {
                        refused.push(format!("**{folder}** has folders inside it, so it holds no {} itself. Say which of them to use, or name a new one.", section.name()));
                        continue;
                    }
                }
                Act::CreateFolder if there.is_some() => {
                    refused.push(format!("There is already a folder **{folder}**."));
                    continue;
                }
                Act::RenameFolder => {
                    if to.is_empty() || to.chars().count() > NAME || to == last(&folder) {
                        continue;
                    }
                }
                Act::MoveFolder => {
                    let now = folder.rsplit_once(SEPARATOR).map_or("", |(up, _)| up);
                    if to == now {
                        continue;
                    }
                    if inside(&to) {
                        refused.push(format!(
                            "**{folder}** cannot go into itself or a folder inside it."
                        ));
                        continue;
                    }
                }
                Act::MergeFolder => {
                    if inside(&to) {
                        refused.push(format!(
                            "**{folder}** cannot be merged into itself or a folder inside it."
                        ));
                        continue;
                    }
                    let id = there.map_or(0, |g| g.id);
                    if is_closed(&to, &groups) && self.count_in(id)? > 0 {
                        refused.push(format!("**{to}** has folders inside it, so it holds no {} itself. Say which of them **{folder}** should be merged into.", section.name()));
                        continue;
                    }
                }
                Act::CreateFolder | Act::DeleteFolder => {}
            }
            let same = |c: &&mut Change| {
                (c.act, c.section, &c.folder, &c.to, &c.from) == (act, section, &folder, &to, &from)
            };
            // Two of a kind for one folder would be one too many.
            if let Some(known) = changes.iter_mut().find(same) {
                posts.retain(|id| !known.posts.contains(id));
                known.posts.extend(posts);
                continue;
            }
            changes.push(Change {
                act,
                section,
                folder,
                to,
                from,
                posts,
                applied: None,
            });
        }
        Ok((changes, refused))
    }

    /// Posts directly in the folder.
    fn count_in(&self, id: i64) -> Result<usize> {
        let sql = "SELECT count(*) FROM membership WHERE group_id = ?";
        let count: i64 = self.conn.query_row(sql, [id], |r| r.get(0))?;
        Ok(count.try_into()?)
    }

    /// A proposed change beside how the library is now, so that it is right after an undo too.
    pub(crate) fn change_now(&self, change: &Change, all: &[Change]) -> Result<Value> {
        let Change { act, section, .. } = *change;
        let groups = self.groups(section)?;
        let by_id = |id: i64| groups.iter().find(|g| g.id == id);
        let by_path = |path: &str| groups.iter().find(|g| g.path == path);
        let at = change
            .applied
            .and_then(|a| by_id(a.at))
            .or_else(|| by_path(&change.folder));
        let into = change
            .applied
            .and_then(|a| by_id(a.into?))
            .or_else(|| by_path(&change.to));
        let mut now = json!({
            "do": act, "section": section, "folder": at.map(|g| g.id), "from": change.from, "path": at.map_or(&change.folder, |g| &g.path),
            "to": into.map_or(&change.to, |g| &g.path), "to_new": !change.to.is_empty() && into.is_none(),
        });
        let after = if change.applied.is_some() {
            "done"
        } else {
            "gone"
        };
        let done = match act {
            Act::CreateFolder => at.is_some(),
            Act::RenameFolder => at.is_some_and(|g| g.name == change.to),
            Act::MoveFolder => change
                .applied
                .is_some_and(|a| at.is_some_and(|g| g.parent == a.into)),
            _ => false,
        };
        let state = match at {
            _ if done => "done",
            None if !matches!(act, Act::AddPosts | Act::MovePosts | Act::CreateFolder) => after,
            _ => "open",
        };
        now["state"] = state.into();
        if act == Act::RenameFolder {
            now["path"] = if done {
                &change.folder
            } else {
                at.map_or(&change.folder, |g| &g.path)
            }
            .as_str()
            .into();
            now["to"] = change.to.as_str().into();
            now["to_new"] = false.into();
        }
        if act.is_about_posts() {
            let sources = self.sources(&change.posts)?;
            // Every other folder, or those it was to leave.
            let start = format!("{}{SEPARATOR}", change.from);
            let left: Vec<i64> = groups
                .iter()
                .filter(|g| {
                    change.from.is_empty() || g.path == change.from || g.path.starts_with(&start)
                })
                .map(|g| g.id)
                .collect();
            let mut placed = Vec::new();
            for source in &sources {
                let mine = self.groups_of(source.post.id, section)?;
                let inside = at.is_some_and(|f| mine.contains(&f.id));
                let settled = match act {
                    Act::TakeOutPosts => !inside,
                    Act::MovePosts => {
                        inside
                            && mine
                                .iter()
                                .all(|g| at.is_some_and(|f| f.id == *g) || !left.contains(g))
                    }
                    _ => inside,
                };
                if settled {
                    placed.push(source.post.id);
                }
            }
            if placed.len() == sources.len() {
                now["state"] = "done".into();
            }
            now["placed"] = json!(placed);
            now["sources"] = json!(sources);
        }
        if let (Act::DeleteFolder | Act::MergeFolder, Some(at)) = (act, at) {
            now["count"] = self.count_in(at.id)?.into();
            now["inside"] = groups
                .iter()
                .filter(|g| g.parent == Some(at.id))
                .count()
                .into();
            // Posts that would be in no folder, unless another change gives them one.
            let sql = "SELECT m.post_id FROM membership m WHERE m.group_id = ?1 AND NOT EXISTS (
                SELECT 1 FROM membership o JOIN groups g ON g.id = o.group_id WHERE o.post_id = m.post_id AND o.group_id <> ?1 AND g.section = ?2)";
            let mut statement = self.conn.prepare(sql)?;
            let only: Vec<i64> = statement
                .query_map(params![at.id, section.name()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let placed = |id: &&i64| {
                let mut others = all.iter().filter(|c| {
                    c.section == section && matches!(c.act, Act::AddPosts | Act::MovePosts)
                });
                !others.any(|c| c.posts.contains(id))
            };
            now["loose"] = only.iter().filter(placed).count().into();
        }
        Ok(now)
    }
}
