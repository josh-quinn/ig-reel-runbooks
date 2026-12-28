# Spec Delta

## MODIFIED Requirements

### Requirement: Quick update reads only what changed
A quick update SHALL read the saved list from the newest post and stop after the first page on which every post is already in the
library. It SHALL read a collection's own list only when Instagram's count for it differs from the count at the last finished
update by something other than the new posts it holds.

#### Scenario: One new page
- **WHEN** the newest page holds two new posts and the second page none
- **THEN** two pages of the saved list are read and no more

#### Scenario: Old post filed later
- **WHEN** the owner adds an Unsorted post saved long ago to the collection Travel
- **THEN** only Travel is read, and the post appears in the folder fed by Travel

#### Scenario: Old post that already has a folder
- **WHEN** the owner adds a post that sits in Outdoors to the collection Travel
- **THEN** only Travel is read, and the post stays in Outdoors

#### Scenario: Count that includes removed posts
- **WHEN** Instagram counts 45 posts in a collection but lists 41, and the count did not change since the last update
- **THEN** the collection is not read again

### Requirement: Full check
The app SHALL offer a full check that reads the whole saved list and applies every placement in it to posts that are new or Unsorted, and
SHALL say beforehand about how long it takes.

#### Scenario: Swap inside a collection
- **WHEN** one Unsorted post was added to a collection and another removed, so its count is unchanged
- **THEN** a quick update may miss it and a full check adds the placement
