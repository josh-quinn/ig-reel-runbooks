# Spec Delta

## Purpose

Lets the owner see later what happened in the app, what went wrong and how many tokens AI used.

## ADDED Requirements

### Requirement: Work is recorded
The app SHALL record each change to folders, undo and redo, import, update, question, prompt, folder plan, folder suggestion and new runbook,
with its time and how it ended. A change to folders and its entry SHALL be saved together. A problem with recording other work SHALL NOT undo
that work.

#### Scenario: Undone change
- **WHEN** the owner makes a folder and presses Undo
- **THEN** the page shows both, the undo first

#### Scenario: Failure
- **WHEN** a prompt fails because Claude cannot be started
- **THEN** its entry says that it failed and holds the full message

#### Scenario: Stopped on purpose
- **WHEN** the owner stops a plan
- **THEN** its entry says so, is no problem, and counts the tokens used until then

### Requirement: Private text is not copied
An entry SHALL NOT hold a prompt text, an answer or a caption. It SHALL point to its post or question, and SHALL show nothing of them after they are
deleted.

#### Scenario: Deleted conversation
- **WHEN** the owner deletes a conversation
- **THEN** the entry of its question stays without the question

### Requirement: Reading the activity
The page SHALL show the newest entries first by day, and more of them as the owner scrolls. The owner SHALL be able to show only folders,
imports, AI work, runbooks or problems, and to open the post or conversation of an entry. An open post SHALL show its own entries.

#### Scenario: Only problems
- **WHEN** the owner chooses "Problems"
- **THEN** the page shows only what failed

### Requirement: Token totals
The page SHALL add up the tokens in and out by kind of AI work for today, 7 days, 30 days and in all. It SHALL NOT show an amount of money,
because a subscription has no price for each request.

#### Scenario: Continued plan
- **WHEN** a plan is continued after a stop
- **THEN** the tokens from before are not counted twice

### Requirement: How long entries are kept
The app SHALL keep all entries unless the owner sets a number of days. Then it SHALL remove older ones when it starts. An upgrade SHALL
record the answers and updates that were kept before.

#### Scenario: First start after the upgrade
- **WHEN** the library already has answers and updates
- **THEN** the page lists them with their own times
