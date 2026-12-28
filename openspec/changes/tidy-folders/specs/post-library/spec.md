# Spec Delta

## ADDED Requirements

### Requirement: Imports file only posts without a folder
An import SHALL put a post into the folders of its collections only if the post is new or Unsorted. A post that already has a folder SHALL
stay where it is, whichever source the import comes from.

#### Scenario: Filed post joins a collection
- **WHEN** a post sits in Outdoors and a later export lists it in the collection Travel for the first time
- **THEN** it stays in Outdoors only

#### Scenario: New post in two collections
- **WHEN** a new post is in the collections Food and Travel
- **THEN** it appears in the folders of both

#### Scenario: Same result from both sources
- **WHEN** the same new posts come from the update program or from Instagram's own download
- **THEN** they end up in the same folders

### Requirement: Recognise a renamed collection without an id
When a source gives no collection ids and a collection has an unknown name, the app SHALL treat it as the known collection that is
missing from the source and shares most of its posts. If none does, or two match equally, it SHALL be a new collection.

#### Scenario: Renamed since the last download
- **WHEN** the collection Food became "Food & drink" and Instagram's own download is imported
- **THEN** new posts go to the folder that Food feeds, and no post appears twice

#### Scenario: Collection that only looks similar
- **WHEN** an unknown collection shares one post with a known one of 40 posts
- **THEN** it is treated as a new collection

### Requirement: New collections make a folder only when needed
An import SHALL make a folder for a new collection only when it puts at least one post into it.

#### Scenario: All posts already filed
- **WHEN** a new collection lists only posts that already have a folder
- **THEN** no folder is made
