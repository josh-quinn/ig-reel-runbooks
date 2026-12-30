# The Reel Runbooks app

Browse and regroup your saved posts on your own Mac.

```
reel-runbooks import ~/Downloads/instagram-export   # any folder with saved_posts.json
reel-runbooks app                                   # then open http://127.0.0.1:8737
```

No export yet? `reel-runbooks-app sample /tmp/sample-export` writes made-up posts to import.
Importing again adds new posts and keeps your own folders, names, icons and order. A collection is still recognised after you rename,
move or merge its folder here, or rename it on Instagram. Only posts without a folder are filed, so a post stays where you put it
([ADR 11](../docs/adr/0011-let-instagram-bring-posts-and-the-app-place-them.md)).

**Updating.** "Update" at the foot of the sidebar fetches new saves and changed collections from Instagram. It stops at the first
saves it knows. The "..." button beside it offers a full check, which also finds posts that you swapped between collections.
Updates only add; what you unsave stays here. The app has no login of its own: it runs a program that you name in
`update_command`, described in [ADR 9](../docs/adr/0009-updates-through-a-program.md).

Without that program, "Update" shows how to get [Instagram's export](https://help.instagram.com/181231772500920) (format JSON, date
range All time) and takes its `saved_posts.json` and `saved_collections.json`. The export has no pictures.

**Folders.** Drag a folder onto another one to combine both in a new folder. If the target is empty or already has folders in it,
the dragged folder moves inside instead. Drag a folder onto the "Folders" heading to take it back to the top level.
Drag it to the edge between two folders to put it there. A level that you never ordered stays in alphabetical order.
Double-click a name to change it and an icon to pick another. The "..." button and a right-click offer the same without dragging.
Drag a post onto a folder to move it there. With several selected, all of them move. "Add to folder" keeps a post in its old folder too.
An open folder shows the posts of every folder in it.

**Runbooks.** The switch at the top of the sidebar shows the runbooks that reel-runbooks made. They have folders of their own,
filed the first time by area and topic, and moving one leaves its post where it is. Search looks through the steps, tags and
topics as well, and a click on a tag shows every runbook that has it.
"Open full view" or a double-click shows a runbook beside its post. "Copy prompt" copies the prompt that asks for a fuller
version; "Develop with AI" runs it on your own Claude Code and saves the answer beside the original.

**Asking.** "Ask AI" beside the search box answers a question about everything you saved, in your own words: find something again,
collect ideas, plan with it. Each part of an answer shows the posts it comes from, and a click opens one beside the answer. What Claude adds
by itself is marked "Not from your library". Follow-up questions continue the conversation. Conversations are kept until you delete
them. A question is two requests to Claude: one for search words, one for the answer from all posts that the app found with
them. When those do not fit in one request, Claude first goes through all of them in parts, which takes a request for each part. In tries
with 1,800 posts most questions took 5 to 35 seconds, and one that needed every post 50. Asking changes nothing in your library.

You can also ask for changes to folders in words: "create a folder called Alps hikes with these", "merge the folders that are about the same
thing", "sort Food by type of meal", "delete my empty folders", "put my unsorted posts where they fit". Claude can add, move and take out
posts, and make, rename, move, merge and delete folders. The answer lists each change. Untick what you do not want, down to a single post,
and press the button; only then does something change, and one Undo takes all of it back. No post is ever deleted. A top-level folder that has
folders inside it gets no posts itself, so Claude picks or proposes one inside it.

When you leave the whole thing to Claude, as in "tidy my folders", the answer offers a plan like the one of "Tidy folders". It takes more
requests, says how many at most, and has its own review.

**Making runbooks.** "Not made yet" lists the saved videos without a runbook. Select some, or press "Make runbooks" for the
newest. The app runs reel-runbooks to download and transcribe each video, a small Claude model writes the text, and
reel-runbooks checks it and deletes the video. On reels of up to a minute this took half a minute each and cost about $0.002.
You can stop at any time; the next run carries on from the last finished step. Photos and carousels have nothing to
transcribe, so use the Runbook prompt for them.

**Playing.** "Play video" and "Swipe through" play an open post in the place of its picture. Nothing is stored: the app passes the video
on from Instagram while it plays, without a login ([ADR 13](../docs/adr/0013-play-posts-without-storing-them.md)). To start at once, it
gets the posts on screen and the next screenful ready while you look at them, with the first half megabyte of each in memory. Set
`media_ahead: no` to ask Instagram nothing before you press play. Private posts, and any the app
cannot get, play in Instagram's own player. An empty `media_command` always uses that player.

**Tidying.** "Tidy folders" asks Claude for a clearer folder tree: broader folders, merged duplicates, large folders split and no
empty ones. A top-level folder that has folders inside it ends up with no posts of its own. The review shows the folders now and after. Untick what should stay as it is, and double-click a planned folder or press
F2 to rename it. Your choices are kept until you apply or discard the plan. A run that stops early, for example at a usage limit,
continues with what is missing. Before applying, the app copies the database to a file ending in `.before-tidy`, which the next tidy
replaces. Runbooks have the same button for their own folders, and new runbooks follow the tidied ones.
"Organize folder" in the menu of a folder does this for that folder alone: it keeps its name and place, and nothing outside it
changes. One plan waits at a time for posts and one for runbooks, so a new plan replaces the waiting one.

The same dialog files unsorted, selected or new posts into the folders you have. New posts of a folder that has folders inside it
wait there until you sort them.

**AI.** Questions, prompts, plans and folder suggestions run your own Claude Code (`claude`) with every tool switched off. A prompt sends
the post's caption, comments, creator and any transcript. A question sends your
folder names, the last questions and answers of the conversation, and for each post that was found the creator, type, folders, the start of
the caption and the start of its runbook. A plan sends each folder's name, number of posts, common hashtags and a few
captions, and for folders that it splits also the creator, hashtags and start of the caption of each post. For runbooks it
sends title, summary and topics instead of caption and hashtags. A folder suggestion sends creator, type, the start of the caption
and your folder names. Nothing moves until you apply it, also for posts you placed yourself.

**What AI used.** Every answer, plan, filing of posts and run of runbooks shows the model, the effort and the tokens in and out, as Claude Code
reports them. Tokens in include those that Claude read from its cache; hover to see how many. The effort is the one from the settings, because
Claude Code does not report it. A request that you stop, and answers from before this was added, have no numbers.

**Activity.** The clock in the header shows what happened: folder changes with undo and redo, imports and updates, AI work, new runbooks, and
what went wrong with the full message. A table adds up the tokens for today, 7 and 30 days, and in all. An open post shows its own history
at the bottom of its panel. Prompts, answers and captions are not copied into the list. It starts with the answers and updates you already had.
Work that you start in the terminal is not listed. `activity_days` in the settings removes older entries when the app starts.

**Related.** An open post or runbook shows up to five others that have something in common with it, each with the reason: rare words that both
use, the same creator, a small folder that holds both. Two shared words are the least, so an item without real matches shows none. This runs
on your machine without AI and without a request.

**Undo.** Every folder change can be undone, the last 20 of them, with Undo in the sidebar or Cmd+Z. A whole tidy is one change.
Redo, or Shift+Cmd+Z, brings an undone change back until you make a new one, also after a restart.
Importing keeps that list: undoing an older change leaves the imported posts in place.

**Appearance.** The sun or moon in the header opens a choice of light or dark, and of the bordered style (the default) or a plain
one. The browser remembers both.

**Keys.** `/` search, `Esc` go back, close the panel or clear the selection, Shift-click select a range. Left and right switch
the tabs of a runbook. In the folder list: up and down
move, left and right close and open, `F2` rename.

## Settings

`~/.config/jq-tools/reel-runbooks/app.yaml`, created once; a missing line means its default.

| Key | Default | |
|---|---|---|
| `data_dir` | `~/development/reel-runbooks-data` | pictures |
| `database` | the database of reel-runbooks | posts, folders and runbooks |
| `port` | `8737` | |
| `ai_command`, `ai_model` | `claude`, `sonnet` | |
| `ai_effort` | `medium` | how hard Claude thinks: `low`, `medium`, `high`, `xhigh` or `max` |
| `activity_days` | none | after how many days Activity forgets an entry; empty keeps all |
| `runbook_model` | `haiku` | writes new runbooks |
| `runbooks_command` | `reel-runbooks` | makes the runbooks and the prompt for a fuller one |
| `media_command` | `yt-dlp` | finds the videos and carousels that play in the app |
| `media_ahead` | `yes` | gets the posts on screen ready to play; `no` waits until you press play |
| `transcribe_command` | none | takes a video path as its last argument, prints the words |
| `update_command` | none | the program behind Update |
| `videos_dir` | none | folder with `<shortcode>.mp4` files; without both, prompts use the text only |
