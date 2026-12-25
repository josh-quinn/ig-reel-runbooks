## ADDED Requirements

### Requirement: Import saved posts
The app SHALL import one export folder: `saved_posts.json` (required, data export shape), and `folders/*.json`,
`metadata.jsonl`, `comments.jsonl` and `media/<shortcode>.jpg` (each optional). Photos, videos and carousels are all
imported, with folders as starting groups. Importing again SHALL add new posts and SHALL NOT undo the owner's group
edits.

#### Scenario: Only the post list
- **WHEN** the folder holds only `saved_posts.json`
- **THEN** the posts are imported and the app is fully usable, with placeholders and no groups

#### Scenario: Second import
- **WHEN** a newer export is imported after the owner moved posts
- **THEN** new posts appear and moved posts stay where the owner put them

### Requirement: Local thumbnails
The app SHALL copy each post's picture from the import into its own data, SHALL show a placeholder when there is none,
and SHALL NOT contact Instagram.

#### Scenario: Missing picture
- **WHEN** a post has no file in `media/`
- **THEN** the post is still listed, with a placeholder

### Requirement: Comments
The app SHALL import comments from `comments.jsonl` and show them with their post.

#### Scenario: Comments added later
- **WHEN** a later import adds comments for a post already imported
- **THEN** the post shows them and its groups are unchanged

### Requirement: Grid and list views
The app SHALL show posts as a grid or a list with a switch between them, keeping the current selection and filters.
The list SHALL include the date saved and mark estimated dates.

#### Scenario: Switch view
- **WHEN** three posts are selected and the owner switches from grid to list
- **THEN** the same three posts are still selected

### Requirement: Search and filter
The app SHALL search captions, creators and hashtags and filter by group and post type across all posts.

#### Scenario: Unsorted posts
- **WHEN** the owner opens "Unsorted"
- **THEN** only posts in no group are shown

### Requirement: Light and dark
The app SHALL offer a light and dark switch and remember the choice.

#### Scenario: Reload
- **WHEN** the owner chooses dark and reloads
- **THEN** the app opens in dark mode

### Requirement: Local only
The app SHALL listen only on the loopback address and SHALL reject requests from other web pages.

#### Scenario: Cross-site request
- **WHEN** a request arrives with a foreign `Origin` or `Host`
- **THEN** it is refused and nothing changes
