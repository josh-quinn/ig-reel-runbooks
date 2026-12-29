# Spec Delta

## ADDED Requirements

### Requirement: Redo an undone change
The sidebar SHALL offer Redo with the name of the change it brings back, for as many steps as were undone. Shift-Command-Z SHALL do the
same. A new change to the folders SHALL end Redo. Redo SHALL keep working after an import and after a restart of the app.

#### Scenario: Several steps
- **WHEN** the owner undoes three changes and chooses Redo three times
- **THEN** the folders are as they were before the first undo, and Undo offers the three changes again

#### Scenario: New change
- **WHEN** the owner undoes a change and then renames a folder
- **THEN** Redo is no longer offered

#### Scenario: Import in between
- **WHEN** the owner undoes a change, an import adds posts, and the owner chooses Redo
- **THEN** the change is back and the imported posts are in their folders

### Requirement: Redo of AI work
A tidy or a folder suggestion that is redone SHALL count as applied again, and SHALL NOT be offered a second time.

#### Scenario: Suggestion
- **WHEN** the owner applies a suggested folder, undoes that and redoes it
- **THEN** the post is in the suggested folder and the suggestion is not offered

#### Scenario: Another plan in between
- **WHEN** the owner undoes a tidy, asks for a new plan and then redoes the tidy
- **THEN** the new plan still waits for its review
