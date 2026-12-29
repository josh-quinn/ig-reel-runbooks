# Spec Delta

## Purpose

Tells the owner which model did each piece of AI work, with which effort, and how many tokens it used.

## ADDED Requirements

### Requirement: Each AI answer reports its use
Every saved AI answer SHALL show the model, the effort, the tokens in and the tokens out. An answer that took several requests SHALL show
their sum. Tokens in SHALL include those read from a cache. The report SHALL still be there after a restart.

#### Scenario: Question to the library
- **WHEN** a question took one request for search words and one for the answer
- **THEN** the answer shows the tokens of both together

#### Scenario: Prompt on a post
- **WHEN** a prompt on a post is answered
- **THEN** the saved answer shows model, effort and tokens

### Requirement: Other AI work reports its use
A plan for folders, a filing of posts and a run that makes runbooks SHALL show the same report for the whole work. Work that is continued
SHALL keep the count from before.

#### Scenario: Continued plan
- **WHEN** a plan stops at a limit and the owner continues it
- **THEN** the report covers the requests before and after

### Requirement: Failed and unknown use
A request that fails and still reports its use SHALL count. When nothing was reported the app SHALL say so and SHALL NOT show zero.

#### Scenario: Failed answer
- **WHEN** the second request of a question fails at a limit
- **THEN** the reason is shown with what was used

#### Scenario: Older answer
- **WHEN** the owner opens an answer from before this change
- **THEN** it says that model and tokens were not reported

### Requirement: Effort is a setting
The owner SHALL be able to set the effort for all AI work of the app. A level that does not exist SHALL be refused with the levels that do.

#### Scenario: Typing mistake
- **WHEN** the settings hold the level "hihg"
- **THEN** the app does not start and names the levels
