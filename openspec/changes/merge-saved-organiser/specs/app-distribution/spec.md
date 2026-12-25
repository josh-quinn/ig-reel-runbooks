# Spec Delta

## Purpose
Defines how a person gets, starts, sets up and updates Reel Runbooks as one product, although it consists of a command-line tool and an
app.

## ADDED Requirements

### Requirement: One install
The install script SHALL install the command-line tool and the app from one checkout, SHALL be safe to run again, and SHALL end with a
check that names everything that is missing and how to get it.

#### Scenario: Fresh Mac
- **WHEN** a person with Homebrew on an Apple Silicon Mac runs the install script from a fresh checkout
- **THEN** `reel-runbooks` and the app are both installed and the check reports ready

#### Scenario: App missing
- **WHEN** the app is not installed and the check runs
- **THEN** it names the app as missing and shows the command that installs it

### Requirement: One command to open the app
`reel-runbooks app` SHALL start the app and print its address. Stopping the command SHALL stop the app.

#### Scenario: Start
- **WHEN** the owner runs `reel-runbooks app`
- **THEN** the app answers at the printed address on this machine only

#### Scenario: Not installed
- **WHEN** the app is not installed and the owner runs `reel-runbooks app`
- **THEN** the command fails and shows how to install it

### Requirement: One import
`reel-runbooks import` SHALL record the reels of an export and import its posts and collections into the app. Running it again SHALL
add only what is new.

#### Scenario: First import
- **WHEN** the owner imports an export on a new machine and opens the app
- **THEN** its posts are in the Posts section and its reels are ready to be fetched

#### Scenario: Only the tool is installed
- **WHEN** the app is not installed and the owner imports an export
- **THEN** the reels are recorded and the command says that the posts were not imported

### Requirement: One settings folder
Both programs SHALL keep their settings in `reel-runbooks/` under the settings root, SHALL create a missing file with defaults, and SHALL
NOT rewrite one that exists. They SHALL use the same database without a setting that names it twice.

#### Scenario: New machine
- **WHEN** neither settings file exists and the app starts first
- **THEN** both programs later open the same database

### Requirement: No login in the product
Nothing in the product SHALL ask for, read or store an Instagram login. Everything except Update SHALL work without a program for it.

#### Scenario: No update program
- **WHEN** `update_command` is not set
- **THEN** importing, browsing, organising and making runbooks all work, and Update explains the setting

### Requirement: One version
Both programs SHALL report the same version.

#### Scenario: Version
- **WHEN** the owner asks each program for its version
- **THEN** both answer 1.0.0
