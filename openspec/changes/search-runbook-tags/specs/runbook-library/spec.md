# Spec Delta

## ADDED Requirements

### Requirement: Search covers tags and topics
The search in the Runbooks section SHALL also look at tags and topics. Each word SHALL match the start of a word in the text, a tag or a
topic of the runbook. A sign without a letter or digit SHALL be ignored. Runbooks whose text
holds all words SHALL come before those found by a tag or topic.

#### Scenario: Word only in a tag
- **WHEN** a runbook has the tag "street-art", its text does not hold the word "street", and the owner searches for "street"
- **THEN** the runbook is found

#### Scenario: One word in the text and one in a tag
- **WHEN** the owner searches for two words, one in the text of a runbook and one in its tags
- **THEN** the runbook is found

### Requirement: Tags can be chosen
A type, topic or tag shown with a runbook SHALL be a button that shows all runbooks with it, whatever folder, search or filter was in use.
The matching filter SHALL show the choice, and clearing it there SHALL show all runbooks again.

#### Scenario: Tag in the list
- **WHEN** the owner chooses the tag "git" on a row
- **THEN** all runbooks with the tag or topic "git" are listed, the Tag filter shows "git", and the row does not open

#### Scenario: Tag in the full view
- **WHEN** the owner chooses a tag in the full view
- **THEN** the list opens with the runbooks that have it
