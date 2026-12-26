# Design

## Context

See proposal.md.

## Decisions

- **The page reads the file and sends its posts**; no multipart upload and no unzip, which would each need more code or a dependency.
- **The app writes them to a temporary folder and runs the same import** as for a folder, so dates and folders follow one rule.
- **Not recorded as an update**: a later run of an update program must not treat this as its last run.

## Risks / Trade-offs

- [Instagram renames its menus] -> the dialog also links Instagram's help article.
