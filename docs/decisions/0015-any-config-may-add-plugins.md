# 0015: Any config may add plugins

**State:** decided

## Context

A plugin is a program with the user's permissions. Until now only a config that the user named could add one, so that converting a document inside a downloaded project could not start that project's programs.

## Decision

Any config may add plugins, including one found in the current directory. Refusing them there was too restrictive for a project that relies on a plugin. The documentation warns about downloaded projects.

## Options

| Option                       | Pros                                           | Cons                                                        |
| ---------------------------- | ---------------------------------------------- | ----------------------------------------------------------- |
| Any config                   | A project's plugins just work; one simple rule | Converting inside a downloaded project can run its programs |
| Only a config the user names | Safe in a downloaded project                   | Every use of a project's plugins needs `--config`           |
