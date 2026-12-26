# Spec Delta

## Purpose
Lets the owner choose how the app separates its regions and items, independent of light and dark.

## ADDED Requirements

### Requirement: Plain and bordered style
The app SHALL offer a plain style, separated by space, and a bordered style, with lines around the sidebar, the side panel and
each item. Both SHALL work in light and dark. The choice SHALL be remembered, and bordered SHALL be the default.

#### Scenario: Reload
- **WHEN** the owner chooses bordered and dark and reloads
- **THEN** the app opens bordered and dark

#### Scenario: Keyboard
- **WHEN** the owner opens Appearance beside an open side panel and presses Esc
- **THEN** only the Appearance box closes and the focus returns to its button
