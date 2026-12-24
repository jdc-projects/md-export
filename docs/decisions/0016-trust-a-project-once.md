# 0016: Trust a project before running its plugins

**State:** decided

## Context

[0015](0015-any-config-may-add-plugins.md) let any config add plugins, which are programs with the user's permissions.
Running md-export in a downloaded project could therefore start that project's programs, with only a warning in the
documentation against it.

## Decision

A config found in the current directory may add or replace plugins once the user has trusted that directory, with
`md-export trust add .`. Until then md-export stops before starting anything. The list is each user's own.

- **Named, user and global configs need no trust**, as the user or an administrator chose them. Automated builds can
  therefore pass `--config`.
- **Only the directory itself is trusted**, not those inside it. Otherwise trusting a directory of projects would cover
  each one downloaded there later.
- **A change to the project does not ask again.** Its author can already change what its plugins do in ways that no
  check of the config would notice, and being asked often teaches people to agree.

The rest of 0015 stays: any config may add plugins, and the first one found applies alone.

## Options

| Option                      | Pros                                               | Cons                                                        |
| --------------------------- | -------------------------------------------------- | ----------------------------------------------------------- |
| Trust each project once     | A downloaded project runs nothing; one step to use | A later change to a trusted project runs without asking     |
| Ask again after each change | Notices a changed config                           | Asks often; must cover every file a plugin uses to be sound |
| Any config, without trust   | Nothing to set up                                  | Running it in a downloaded project can start its programs   |
| Only a config that is named | Nothing to keep                                    | Every use of a project's plugins needs `--config`           |
