# 0015: Any config may add plugins

**State:** decided

## Context

A plugin is a program with the user's permissions. Until now only a config that the user named could add one, so that running md-export in a downloaded project could not start that project's programs.

## Decision

Any config may add plugins, including one found in the current directory. Refusing them there was too restrictive for a project that relies on a plugin. The documentation warns about downloaded projects.

The first config found applies alone: named, local, user, then global. Merging them would make it hard to tell where a setting or a plugin came from.

## Options

| Option                       | Pros                                           | Cons                                                      |
| ---------------------------- | ---------------------------------------------- | --------------------------------------------------------- |
| Any config                   | A project's plugins just work; one simple rule | Running it in a downloaded project can start its programs |
| Only a config the user names | Safe in a downloaded project                   | Every use of a project's plugins needs `--config`         |
