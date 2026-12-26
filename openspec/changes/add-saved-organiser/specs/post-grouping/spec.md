## ADDED Requirements

### Requirement: Manual grouping
The owner SHALL be able to create, rename, merge and delete groups, and to move, add and remove one or many posts. A
post MAY be in several groups. Deleting a group SHALL NOT delete posts.

#### Scenario: Move several posts
- **WHEN** the owner selects several posts and moves them to another group
- **THEN** all of them leave the current group and join the other one

### Requirement: AI proposes, owner applies
The app SHALL let the owner ask AI to regroup, combine and split groups, and SHALL show the proposals for review. No
proposal SHALL take effect until applied, and an applied batch SHALL be undoable.

#### Scenario: Partial apply
- **WHEN** the owner unticks one proposal and applies the rest
- **THEN** only the ticked changes happen

### Requirement: Manual placements win
AI SHALL NOT propose moving a post the owner placed by hand.

#### Scenario: Later AI run
- **WHEN** AI regroups after the owner moved a post
- **THEN** no proposal touches that post's groups
