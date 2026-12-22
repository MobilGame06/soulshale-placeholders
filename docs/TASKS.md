# soulshale-placeholders: tasks

A PlaceholderAPI for Soulshale. Research: `docs/research/01` (PlaceholderAPI), `02` (LuckPerms
placeholders), `03` (SDK survey). Everything the user reads is English.

## Position in the system

* The Soulshale host already resolves `%namespace_params%` and `{namespace_params}` in one pass and lets
  each plugin register namespaces (`services::register_placeholders`). It lists providers
  (`services::providers`). Plugins are independent: there is no hard dependency anywhere.
* This plugin adds what the host does not: a registry of expansions with metadata, built-in
  expansions, nested and relational placeholders, formatting, config-defined placeholders, `/papi`
  commands and a parse API.
* **Optional everywhere.** Without this plugin every other plugin keeps working (they call the host
  contract and get `NotFound`/unresolved text). This plugin works without a permissions or
  economy plugin; the `groups` and `economy` expansions answer only when a provider exists
  (host contracts `Groups`, `Economy`). `soulshale-perms` does not depend on this plugin: it registers
  its own namespaces (`perms`, and `luckperms` for drop-in compatibility) with the host.

## Architecture (crate `soulshale_placeholders`, `#![forbid(unsafe_code)]`)

```
src/lib.rs            Plugin impl, wiring (core agent)
src/settings.rs       config.toml (core)
src/engine/           pure logic, no SDK, unit tested (core)
    parse.rs          tokens for %id_params% and {id_params}, escapes, nesting, depth limit
    expansion.rs      trait Expansion, Context, Info, Registry
    format.rs         colours (&-codes), booleans, numbers, durations, dates
src/host.rs           registers every expansion's namespace with the host (core)
src/snapshot.rs       snapshot of player/server data refreshed on the global owner (core)
src/lifecycle.rs      events, refresh task, reload (core)
src/lang.rs           messages EN/DE (commands agent)
src/commands/         /papi (commands agent)
src/expansions/mod.rs register_all (core; stubs below)
src/expansions/game/  player, server, world, time        (game agent)
src/expansions/util/  math, formatter, string, progress, changeoutput, random, animation (util agent)
src/expansions/data/  custom (config-defined), parseother, playerlist, rel (data agent)
src/expansions/services/ groups, economy, permissions-style checks via host contracts (services agent)
```

### Contract between the parts

```rust
pub trait Expansion: Send + Sync + 'static {
    fn identifier(&self) -> &str;            // namespace, lower case, [a-z0-9.-]
    fn author(&self) -> &str;
    fn version(&self) -> &str;
    fn description(&self) -> &str { "" }
    fn persist(&self) -> bool { true }       // survives /papi reload
    fn placeholders(&self) -> Vec<String>;   // for /papi info, like `%player_name%`
    fn request(&self, cx: &Context, params: &str) -> Option<String>;
}
pub struct Context<'a> { pub player: Option<Uuid>, pub other: Option<Uuid> /* relational */, ... }
impl Context { pub fn resolve(&self, text: &str) -> String  /* nested, depth-limited */ }
```

`None` = not mine (text stays). `Some("")` = replace with nothing.

## Features (P0 = must, P1 = should, P2 = later)

| Prio | Feature | Owner |
|---|---|---|
| P0 | Parser/resolver with `%`, `{}`, escapes, nested `{}` inside `%`, depth limit, `contains` | core |
| P0 | Expansion registry, host bridge, unregister on disable, `persist` | core |
| P0 | Snapshot of global-owner data, refresh task + events | core |
| P0 | config.toml, reload | core |
| P0 | `/papi` list, info, parse, bcparse, parserel, reload, version, help, register/unregister (own expansions), with permission nodes `soulshale-placeholders.*` | commands |
| P0 | `player`, `server`, `world`, `time` expansions | game |
| P0 | `math`, `formatter`, `string`, `progress`, `changeoutput`, `random`, `animation` | util |
| P0 | `custom` (config-defined: static, list, conditional, map), `parseother`, `playerlist`, `rel` | data |
| P0 | `groups` (prefix/suffix/meta/groups via Groups contract), `economy` (balance via Economy contract), `vault`-compatible names | services |
| P1 | Relational placeholders `%rel_<ns>_<params>%` through our API and `/papi parserel` | data |
| P1 | Debug mode, per-expansion enable switch, expansion config sections | core |
| P1 | `luckperms` namespace inside soulshale-perms (22 LuckPerms placeholders) | perms agent |
| P2 | eCloud (not applicable), `dump`, `provide_service` API table | later |

## Documentation and quality

* README (English): install, config, every expansion with all placeholders, commands/permissions,
  optional integrations, API for plugin authors (host contract + how nesting works), limits.
* CHANGELOG, docs/research. Unit tests for engine and each expansion; `cargo fmt`, `cargo clippy
  --all-targets -- -D warnings`, `cargo test`.
* Commits are written as if the repo were public (no local paths, names, secrets); no co-author line.
