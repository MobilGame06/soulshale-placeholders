# Commands

`/papi` (alias `/placeholderapi`). Messages follow the client language (English or German);
the console and players with an unknown language use `general.language`.

| Command | Node | What it does |
|---|---|---|
| `/papi`, `/papi help [page]` | `soulshale-placeholders.command` | Help; lists only the lines the sender may use (the console sees all), 8 per page |
| `/papi version` | `soulshale-placeholders.version` | Version and number of active expansions |
| `/papi list` | `soulshale-placeholders.list` | Namespaces of this plugin (version, owner, state) and of other plugins (from the host's providers); at most 50 lines |
| `/papi info <expansion>` | `soulshale-placeholders.info` | Author, version, description, owner, persistent, state and up to 50 placeholders; for another plugin's namespace it shows the providing plugin |
| `/papi parse <player\|me\|--null> <text>` | `soulshale-placeholders.parse` | Resolves `%id_params%` and `{id_params}` and shows the result |
| `/papi bcparse <player\|me\|--null> <text>` | `soulshale-placeholders.bcparse` | Same, sent to every online player |
| `/papi parserel <player> <player> <text>` | `soulshale-placeholders.parserel` | Relational parse (`%rel_<id>_<params>%`) for two online players; `me` allowed, `--null` not |
| `/papi reload` | `soulshale-placeholders.reload` | Re-reads the config, rebuilds config-defined expansions, reports the count and warnings |
| `/papi enable <expansion>` | `soulshale-placeholders.enable` | Switches an expansion on until the next reload or restart |
| `/papi disable <expansion>` | `soulshale-placeholders.disable` | Switches it off (its namespace leaves the host) until the next reload or restart; use `[expansions] disabled` in the config to keep it off |
| `/papi unregister <expansion>` | `soulshale-placeholders.unregister` | Removes an expansion from this plugin's registry until the next reload; other plugins' namespaces cannot be removed |
| `/papi dump` | `soulshale-placeholders.dump` | Prints a debug summary (version, counts, providers, settings) to the sender. Nothing is uploaded |
| `/papi debug [on\|off]` | `soulshale-placeholders.debug` | Toggles debug logging until the next reload |

All nodes default to operators. `soulshale-placeholders.admin` is registered as the name for
"everything", but the host does no wildcard expansion: grant `soulshale-placeholders.*` with a
permissions plugin that expands wildcards (such as `soulshale-perms`), or the single nodes.
`register` and `ecloud` of PlaceholderAPI do not exist: expansions are built in or defined in
the config.

## Output and safety

* The text of `parse`, `bcparse` and `parserel` is one greedy argument, so `%`, `{`, `}` and `*`
  are fine. Results are never read as MiniMessage: they are sent as plain text, or with `&`
  codes rendered when `format.translate_colors` is on. Output is cut at 2000 characters.
* Every user-supplied value inside a message (names, descriptions, placeholders) is escaped
  once; replies cannot contain tags from input.
* `me` needs a player; the console gets a message that says so. `--null` parses without a
  player.
* Tab completion offers subcommands the sender may use, expansion identifiers, player names
  and, for `parse`, `%<id>_` (`{<id>_` for `bcparse`) prefixes, at most 100 entries.
* Without a node a subcommand is hidden: no completion, no usage, no feedback.
