# Spec Delta

## Purpose

Lets the owner ask the library questions in plain words and get answers that show which saved posts and runbooks they come from.

## ADDED Requirements

### Requirement: Ask in plain words
The app SHALL let the owner ask a question in plain words, and SHALL answer it from the saved posts and runbooks. It SHALL find posts
that fit the question without holding its words.

#### Scenario: Other words than the caption
- **WHEN** the owner asks for "art activities to do on the weekend" and a saved post is about lino printing
- **THEN** that post can be found and used in the answer

#### Scenario: Runbooks and posts
- **WHEN** a matching post has a runbook
- **THEN** the answer can use the runbook, and the post appears once

#### Scenario: Nothing changes
- **WHEN** a question is answered
- **THEN** all posts, folders and runbooks are as they were before

### Requirement: Answers with sources
Every part of an answer SHALL either show the saved posts it comes from or be marked as not from the library. The app SHALL show only
posts that exist in the library and that it offered to Claude.

#### Scenario: Open a source
- **WHEN** the owner chooses a source of an answer
- **THEN** the post opens beside the answer, with its runbook if it has one

#### Scenario: Invented source
- **WHEN** Claude names a post that it was not given
- **THEN** that source is left out

#### Scenario: General knowledge
- **WHEN** a part of the answer rests on no saved post
- **THEN** it is marked as not from the library

### Requirement: Say when the library holds too little
The app SHALL say so when it finds nothing, or too little, for a question.

#### Scenario: Nothing found
- **WHEN** no post fits the question
- **THEN** the app says that nothing was found and does not ask Claude for an answer

#### Scenario: Little found
- **WHEN** the posts cover only a small part of the question
- **THEN** the answer says that the library holds little about it

### Requirement: Conversations
The app SHALL take a follow-up question as part of the conversation. It SHALL keep conversations, list them, open them again and
delete one when the owner asks.

#### Scenario: Follow-up
- **WHEN** the owner asks "only the ones without a car" after an answer about day trips
- **THEN** the new answer is about day trips

#### Scenario: After a restart
- **WHEN** the owner restarts the app and opens an earlier conversation
- **THEN** its questions, answers and sources are there

#### Scenario: Delete a conversation
- **WHEN** the owner deletes a conversation and confirms
- **THEN** its questions and answers are gone and the posts stay

### Requirement: Progress, stop and failure
The app SHALL show what it does while it works on a question, show the posts it found before the answer is ready, and let the owner stop.
A question SHALL NOT wait for other AI work, and stopping it SHALL NOT end other AI work.

#### Scenario: Stop
- **WHEN** the owner stops a question while folders are being planned
- **THEN** the question ends and the planning goes on

#### Scenario: Failure
- **WHEN** Claude Code fails
- **THEN** the reason is shown and the question can be asked again without typing it
