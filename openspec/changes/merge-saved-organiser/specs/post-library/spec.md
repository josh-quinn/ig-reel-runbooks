# Spec Delta

## ADDED Requirements

### Requirement: Posts that only a collection lists
Instagram leaves some posts out of the saved list although a collection still holds them. An import SHALL add such a post, put it in the
folder of its collection, and give it the date in the collection's file, marked as estimated.

#### Scenario: Missing from the saved list
- **WHEN** a collection's file in the export holds a post that `saved_posts.json` does not
- **THEN** the post is in the library and in the folder of that collection, and the import counts it as new

#### Scenario: Collection that cannot be read
- **WHEN** an entry in a collection's file has no link to a post
- **THEN** the import skips that entry and says how many it skipped
