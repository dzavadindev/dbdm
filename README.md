<p align="center">
    <img  style="transform: scale(1.4)" src="./media/dbdm-logo.svg"/>
</p>

# DBDM - Dan's Boring Dotfiles Manager

A simple utility to match the system state to the state defined in the config file, by creating symlinks or independent copies of config files.

## Overview

DBDM (Dan's Boring Dotfiles Manager) is a small Rust CLI that keeps your
system's dotfiles in sync with a declarative config. It reads a `dbdm.conf`
in the current directory, validates its links, and then creates or fixes
symlinks so real config files point to the sources you define.


Some main functionalities is to check whether each link already points to the intended target, sync by replacing missing/empty targets, or prompting when a conflict exists, to back up conflicting files/dirs before replacement. 

And optional `--force` mode to skip prompts and replace immediately.

## Installing

Build and install locally from the repo:

```sh
cargo install --path . --root-dir {/usr | /usr/local}
```

Cargo bin path must be in your $PATH though

## Usage

Run `dbdm` from the directory containing `dbdm.conf`:

```sh
dbdm check
dbdm sync
```

Flags:
- `--force`: replace conflicting targets without prompting.

Commands:
- `check` prints green entries when links point to their sources or copies have matching contents, red otherwise.
- `sync` prints a plan, previews conflicts, and asks how to resolve them:
  - replace, backup+replace, or skip.

## Config Definition 

DBDM expects a `dbdm.conf` in the current directory. Each line declares a link or copy:

```
link = <from> <to>
copy = <from> <to>
```

Those links must be full paths, including the name of the link to be made. Additionally, its possible to use keywords that are expanded during parsing from the environment variables of the user running the util.

Example using keywords:

```
link = !here/nvim !xdg_conf/nvim
link = !here/.gitconfig !home/.gitconfig
copy = !home/.dotfiles/file.a !xdg_conf/newdir/
```

Supported keywords are:
- `!here` -> current working directory
- `!home` -> `$HOME`
- `!xdg_conf` -> `$XDG_CONFIG_HOME` (or `~/.config` if unset)

### One-time copies

`copy` supports regular source files, with the same keyword expansion and path
validation as `link`. If the destination is an existing directory, the source
filename is appended; otherwise it names the new file. Parent directories (and
directories named with a trailing `/`) must already exist.

Copies are independent files, not symlinks: editing the source does not change
the destination. Subsequent syncs leave identical regular files untouched.
Any existing differing target, including an empty file or symlink, prompts for
**replace** or **skip**, followed by the usual plan confirmation. Conflicts show
a unified diff with source lines marked `-` and target lines marked `+` using
the system `diff` command (which must be installed). Binary files are reported
as differing; directories and broken symlinks cannot be diffed. Preview errors
are reported before the decision prompt. `--force` replaces without prompting.
Copy replacement never follows a destination symlink, and does not replace
directories. Directory sources are only supported by `link`.

## Notes

When you choose backup, DBDM moves the existing `<to>` into a `.bak.dbdm` path and then creates the symlink. Backups are placed next to the source (or its parent for files), with numeric suffixes if needed, e.g. `nvim.bak.dbdm`, `nvim.bak.dbdm.1`.
