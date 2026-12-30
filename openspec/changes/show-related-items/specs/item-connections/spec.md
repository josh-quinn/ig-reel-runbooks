# Spec Delta

## Purpose

Lets the owner go from one saved item to others that belong to it, across folders, and see why they belong together.

## ADDED Requirements

### Requirement: Related items
The panel of an open post or runbook SHALL list up to five other items that have most in common with it, the closest first. Items SHALL share at
least two words that are rare in the library. Rare words and small shared folders SHALL count more than common words and large folders. Words
that say nothing about the subject, links and names of accounts SHALL NOT count.

#### Scenario: Two posts about the same subject
- **WHEN** the owner opens a post about sourdough bread, and another saved post mentions sourdough and baking
- **THEN** the panel lists that other post

#### Scenario: Nothing in common
- **WHEN** no other item shares two rare words with the open post
- **THEN** the panel shows no list

#### Scenario: The same caption twice
- **WHEN** another post has exactly the same caption
- **THEN** it is not listed as related

### Requirement: The reason
Each related item SHALL show why it is listed: up to three words that both have, and also the same creator and a small folder that holds both when
that is so.

#### Scenario: Shared folder
- **WHEN** two posts about surfing are both in a folder of 12 posts
- **THEN** the reason names the shared words and the folder

### Requirement: Going to a related item
The owner SHALL be able to open a related item with the mouse and the keyboard, and the focus SHALL move to its title. The open post SHALL be shown
without waiting for the list.

#### Scenario: Post without a runbook
- **WHEN** the owner chooses a post without a runbook in the panel of a runbook
- **THEN** the post opens in Posts

### Requirement: Local work only
Finding related items SHALL use only the library on this machine, without AI and without a request.

#### Scenario: No connection
- **WHEN** the machine is offline
- **THEN** the related items are shown
