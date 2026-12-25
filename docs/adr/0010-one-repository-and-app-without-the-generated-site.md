# 0010. One repository and one product, without the generated site

- **Status**: Accepted
- **Date**: 2026-12-25
- **Spec**: [openspec/changes/merge-saved-organiser](../../openspec/changes/merge-saved-organiser)

## Context

A separate app showed, filed and made runbooks, but needed this tool for every download and shared its database. Neither could be
installed or released alone. The generated site did part of what the app does.

## Decision

We will keep the app in this repository in `app/`, a Rust crate, beside the Python tool in `src/`, and release both as Reel Runbooks
with one version. `reel-runbooks` stays the one command; the app is its own program that `reel-runbooks app` starts. We will remove the
generated site. This ends the part of ADR 0002 that lists the site among the generated views; the rest of ADR 0002 stands.

## Consequences

One install, one check and one release. Building the app needs Rust. Two languages stay, so CI and Dependabot cover both.
The markdown notes, index pages and search are unchanged.

## Alternatives considered

- **Two repositories**: two releases that only work together.
- **Rewrite one part in the other's language**: each part works, and a rewrite gains nothing.
- **Keep the site**: a second viewer to maintain that does less.
