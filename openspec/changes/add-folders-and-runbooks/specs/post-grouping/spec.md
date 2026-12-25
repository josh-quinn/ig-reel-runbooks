# Spec Delta

## ADDED Requirements

### Requirement: Use the smallest model that does the job
Sorting posts into folders SHALL use the model and effort set for sorting, and planning new folders and merges SHALL use the
ones set for planning. Defaults SHALL be a small model for sorting and a medium one for planning, both at low effort. AI
SHALL see folders as full paths and SHALL be able to suggest a sub-folder.

#### Scenario: Default run
- **WHEN** the owner organises 300 posts without changing settings
- **THEN** one planning request goes to the medium model and every sorting request goes to the small one

### Requirement: Know the cost first
Before a run the app SHALL show how many posts and requests it covers and its approximate cost. After a run it SHALL show what
the run used.

#### Scenario: Large run
- **WHEN** the owner chooses All posts
- **THEN** the dialog shows posts, requests and approximate cost before anything is sent

### Requirement: Do not pay twice
A run SHALL skip posts the owner placed by hand, posts with a suggestion waiting, and posts that AI already checked and left
where they are, unless the owner asks to check those again. Results SHALL be stored after every batch, so a stopped run
resumes with the posts that are left.

#### Scenario: Run again
- **WHEN** the owner runs the same scope twice with no new posts
- **THEN** the second run sends nothing and says so

#### Scenario: Stopped run
- **WHEN** the owner stops a run after two of five batches and starts it again
- **THEN** only the posts of the other three batches are sent
