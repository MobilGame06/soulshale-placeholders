# LuckPerms PlaceholderAPI inventory

Research for a Rust permission plugin that must answer the same placeholders as LuckPerms.
Status legend: **VERIFIED** = read from a fetched source; **UNVERIFIED** = not confirmed, from memory or inference.

## 1. Sources and what could be read

| Source | Result |
|---|---|
| https://luckperms.net/wiki/Placeholders | Fetch returned only the page title. Not usable. |
| https://luckperms.netlify.app/wiki/Placeholders | Fetch returned only the title. Not usable. |
| https://github.com/LuckPerms/LuckPerms/wiki/Placeholders/2d0727476060f7fb46ae3a502634ce5b8a8e2978 | Archived GitHub wiki, full list of 22 placeholders with descriptions. **VERIFIED** for names and descriptions. No return-value tables. |
| https://api.extendedclip.com/expansions/luckperms/ | PlaceholderAPI expansion page, same 22 placeholder syntaxes, no descriptions. **VERIFIED** for syntax. |
| https://github.com/LuckPerms/placeholders (repo) | Modules: `bukkit-placeholderapi/`, `bukkit-mvdw/`, `fabric-placeholderapi/`, `hytale-placeholderapi/`. Bukkit expansion file: `bukkit-placeholderapi/src/main/java/me/lucko/luckperms/placeholders/LuckPermsExpansion.java`. **VERIFIED.** |
| `LuckPermsExpansion.java` (raw) | Expansion identifier is `luckperms`. It does not parse any placeholder itself. `onPlaceholderRequest(Player, String identifier)` passes the raw identifier to `PlaceholderResolver.resolve(context, identifier)`, returns `""` if any dependency is null. **VERIFIED.** |
| `PlaceholderResolver` / `PlaceholderContext` | Imported from package `me.lucko.luckperms.common.placeholders` (in the LuckPerms core repo). The raw URL for the core file returned 404 on `master` and the directory listing did not show a `placeholders` folder. The actual parsing logic (true/false strings, colour codes, formatting) is **UNVERIFIED**. |
| LuckPerms GitHub code search | Requires login, not fetchable. |

Consequence: the full list of names and syntax below is verified. Exact boolean output strings, missing-value behaviour and colour-code handling are **UNVERIFIED** and must be checked against `PlaceholderResolver` (or by running the expansion on a test server with `/papi parse <player> %luckperms_...%`) before the Rust clone is considered a drop-in.

## 2. Placeholder inventory (22 placeholders)

Prefix is `luckperms`. Every placeholder is `%luckperms_<key>%`. The PlaceholderAPI expansion page and the wiki both list exactly these 22 syntaxes. The wiki describes arguments as the text after the last underscore-separated key, e.g. `%luckperms_meta_some-key%`.

### 2.1 Player info

| # | Placeholder | Argument | Returns (from wiki description) | Status |
|---|---|---|---|---|
| 1 | `%luckperms_prefix%` | none | Player's prefix (resolved from the user's cached meta/prefix stacking). | VERIFIED (name), UNVERIFIED (exact value rules) |
| 2 | `%luckperms_suffix%` | none | Player's suffix. | VERIFIED (name), UNVERIFIED (exact value rules) |
| 3 | `%luckperms_meta_<meta key>%` | meta key, e.g. `some-key` | Value of the meta key for the user (value of the highest-weight inherited meta). Empty if unset. | VERIFIED (syntax); empty-value behaviour UNVERIFIED |
| 4 | `%luckperms_prefix_element_<element>%` | element name, e.g. `highest_on_track_staff` | Value of a prefix stacking element. Valid element names are in the LuckPerms "Prefix & Suffix stacking" wiki page (not fetched). | VERIFIED (syntax); element list UNVERIFIED |
| 5 | `%luckperms_suffix_element_<element>%` | element name | Same as 4 for suffixes. | VERIFIED (syntax); element list UNVERIFIED |
| 6 | `%luckperms_context_<context key>%` | context key, e.g. `server` | Value of the context key for the user's current query. Empty string if the context is not set. | VERIFIED (syntax and empty rule) |
| 7 | `%luckperms_groups%` | none | Comma-separated list of all groups the player inherits (direct and inherited). Separator is `,` (no space stated). | VERIFIED (text), separator spacing UNVERIFIED |
| 8 | `%luckperms_primary_group_name%` | none | Name of the user's primary group. | VERIFIED |

### 2.2 Permissions

| # | Placeholder | Argument | Returns | Status |
|---|---|---|---|---|
| 9 | `%luckperms_has_permission_<permission>%` | permission node, e.g. `essentials.fly` | Boolean. True if the node is set directly on the user (exact node, no wildcard, no inherited nodes). | VERIFIED (semantics); boolean strings UNVERIFIED |
| 10 | `%luckperms_inherits_permission_<permission>%` | permission node | Boolean. True if set directly or inherited from groups. Does not evaluate wildcards. Wiki says `check_permission` is the preferred variant. | VERIFIED (semantics); boolean strings UNVERIFIED |
| 11 | `%luckperms_check_permission_<permission>%` | permission node | Boolean. Evaluates the permission the same way a plugin `Player.hasPermission` call would, including wildcards and the full calculator result. | VERIFIED (semantics); boolean strings UNVERIFIED |

Notes:
- Wiki and MiniPlaceholders docs (search snippet only) mention a tristate/undefined result for the check variant. **UNVERIFIED.**
- Wildcard handling in 9 and 10 is what the wiki states; the exact result for a missing node (`false` vs empty) is **UNVERIFIED**.

### 2.3 Groups

| # | Placeholder | Argument | Returns | Status |
|---|---|---|---|---|
| 12 | `%luckperms_in_group_<group>%` | group name | Boolean. Direct membership only, inherited groups excluded. | VERIFIED (semantics); boolean strings UNVERIFIED |
| 13 | `%luckperms_inherits_group_<group>%` | group name | Boolean. Direct or inherited membership. | VERIFIED (semantics); boolean strings UNVERIFIED |
| 14 | `%luckperms_highest_group_by_weight%` | none | Name of the highest-weight group the user has (direct and inherited). | VERIFIED (text) |
| 15 | `%luckperms_lowest_group_by_weight%` | none | Name of the lowest-weight group the user has. | VERIFIED (text) |

Group weight is the `weight` attribute of the group, falling back to the group ordering used by LuckPerms; exact tie-breaking is **UNVERIFIED**.

### 2.4 Tracks

| # | Placeholder | Argument | Returns | Status |
|---|---|---|---|---|
| 16 | `%luckperms_on_track_<track>%` | track name | Boolean. True if the user's **primary** group is on the track. | VERIFIED (semantics); boolean strings UNVERIFIED |
| 17 | `%luckperms_has_groups_on_track_<track>%` | track name | Boolean. True if the user inherits any group on the track. | VERIFIED (semantics); boolean strings UNVERIFIED |
| 18 | `%luckperms_first_group_on_tracks_<tracks>%` | comma-separated track list, e.g. `staff,donor` | Name of the first group the user has on the tracks, checked in the given order. | VERIFIED (text); empty-result rule UNVERIFIED |
| 19 | `%luckperms_last_group_on_tracks_<tracks>%` | comma-separated track list | Same as 18, checked in reverse order. | VERIFIED (text); empty-result rule UNVERIFIED |

Note: the wiki example for 17 reads `%luckperms_on_track_donor%`, which is almost certainly a copy error. Treat it as a known wiki typo, not a separate placeholder.

### 2.5 Expiry times

| # | Placeholder | Argument | Returns | Status |
|---|---|---|---|---|
| 20 | `%luckperms_expiry_time_<permission>%` | permission node | Time remaining until the directly set node expires. Empty string if the user does not have it. | VERIFIED (semantics); time format (e.g. `1d 2h`) UNVERIFIED |
| 21 | `%luckperms_inherited_expiry_time_<permission>%` | permission node | Same as 20 but also checks inherited nodes. | VERIFIED (semantics); time format UNVERIFIED |
| 22 | `%luckperms_group_expiry_time_<group name>%` | group name | Time remaining until the user's membership of the group expires. Empty if not a member. | VERIFIED (semantics); time format UNVERIFIED |

Note: the wiki example for 21 reads `%luckperms_expiry_time_essentials.fly%`, a copy of 20. Only the syntaxes above exist.

## 3. Placeholders the task listed that are NOT in the verified inventory

These were named in the research request. None of them appears in the official wiki list or the expansion page, so they must **not** be implemented as LuckPerms-compatible unless a later source proves otherwise.

| Name from request | Status |
|---|---|
| `group_meta` | Not in list. UNVERIFIED / likely nonexistent. |
| `group_prefix_<g>`, `group_suffix_<g>` | Not in list. UNVERIFIED / likely nonexistent. |
| `meta_all` | Not in list. UNVERIFIED / likely nonexistent. |
| `full_display_name` | Not in list. UNVERIFIED / likely nonexistent. |
| `inherited_groups` | Not in list. UNVERIFIED / likely nonexistent. |
| `current_group_on_track_<t>`, `next_group_on_track_<t>`, `previous_group_on_track_<t>` | Not in list. UNVERIFIED / likely nonexistent. |
| `primary_group_name_with_...` | Not in list. UNVERIFIED / likely nonexistent. |

The request's shorthand `prefix_element_<n>` is correct (item 4), `has_permission_`, `inherits_permission_`, `check_permission_`, `in_group_`, `inherits_group_`, `on_track_`, `has_groups_on_track_`, `expiry_time_`, `group_expiry_time_`, `highest_group_by_weight`, `lowest_group_by_weight`, `groups`, `primary_group_name`, `prefix`, `suffix`, `meta_<key>`, `context_<key>`, `first_group_on_tracks_<tracks>`, `last_group_on_tracks_<tracks>` are all in the list.

## 4. Output formatting (what is VERIFIED vs UNVERIFIED)

- **Booleans:** The wiki says the boolean placeholders are "true/false" checks. The exact strings returned (`true`/`false`, `yes`/`no`, or a configurable value), and the value for a missing user (player offline or not loaded), are **UNVERIFIED**. Fetch `PlaceholderResolver` in `me.lucko.luckperms.common.placeholders` to confirm.
- **Missing values:** Wiki states empty output for context, expiry-time (not set) and group-expiry (not member). Other placeholders (prefix, suffix, meta, group names) returning empty vs a default string: **UNVERIFIED**.
- **Colour codes:** No source fetched says LuckPerms translates `&` or `§` codes in placeholder output. The prefix/suffix values are returned raw as stored in meta (so legacy `&` codes stay `&`). **UNVERIFIED.** PlaceholderAPI itself does not translate colours unless the calling plugin does.
- **Lists:** `%luckperms_groups%` is comma-separated (wiki). Whether a space follows the comma is **UNVERIFIED**.

## 5. How LuckPerms uses PlaceholderAPI in the other direction

- The Bukkit expansion (`LuckPermsExpansion.java`) only registers with PlaceholderAPI and forwards the identifier to LuckPerms' own resolver. LuckPerms does **not** parse PlaceholderAPI placeholders itself in this direction. **VERIFIED** (for the expansion layer).
- Whether LuckPerms core parses `%...%` inside its own messages, command output, or meta values (e.g. a prefix containing `%player_name%`): **UNVERIFIED.** Most server software that does this does it through PlaceholderAPI at display time (chat plugin), so LuckPerms itself is expected not to. Check the core repo.
- Paper plugins usually call `PlaceholderAPI.setPlaceholders(player, text)` and the expansion is then resolved. This is the consumer side; a Rust clone must expose the same text output via the same placeholder names.

## 6. Vault mapping (general knowledge, not fetched)

Not verified in this session (Vault wiki and LuckPerms Vault hook source were not fetched). From general knowledge, **UNVERIFIED**:
- LuckPerms registers Vault `Permission` (has/add/remove/group methods) and `Chat` (getPlayerPrefix/getPlayerSuffix, meta) providers when Vault is present.
- `Permission.getPrimaryGroup` maps to the user's primary group; `getGroups` maps to inherited groups; `playerInGroup` maps to inherited membership check.
- `Chat.getPlayerPrefix` maps to the prefix stacking result; `getGroupPrefix` to the group's prefix meta.
- Economy is not provided by LuckPerms.

## 7. Drop-in requirements for a Rust clone

To be a drop-in for Paper plugins reading `%luckperms_...%`, the clone must:
1. Register under the PlaceholderAPI identifier `luckperms` (the expansion name). Plugins never see the identifier except as the prefix.
2. Implement the 22 syntaxes in section 2 exactly, with the same argument separators (`_` for single args, `,` for track lists).
3. Return the same boolean representation as LuckPerms (UNVERIFIED, must match after the resolver source is read).
4. Return empty strings for the "not set" cases listed in section 2.
5. Use LuckPerms-compatible concepts: user nodes with expiry, group nodes with weight, meta with the highest-weight winning, tracks with ordered group lists, contexts (at least `server`, `world`, `world_type` style keys from the query).
6. Keep the Vault-facing behaviour from section 6 if Vault compatibility is wanted.

Because the resolver source is not confirmed, items 3 and the empty-value rules must be verified before release.

## 8. Table: placeholder | needs data from

Difficulty: **easy** = one lookup on the user/group record; **medium** = needs node/meta resolution, inheritance or weights; **hard** = needs track ordering, expiry arithmetic, contexts or the full permission calculator.

| Placeholder pattern | Data needed | Difficulty |
|---|---|---|
| `luckperms_prefix` | user meta (prefix stacking, highest weight) | medium |
| `luckperms_suffix` | user meta (suffix stacking, highest weight) | medium |
| `luckperms_meta_<key>` | user meta nodes, inherited meta, weights | medium |
| `luckperms_prefix_element_<element>` | user + group prefix nodes, track-based elements, stacking definitions | hard |
| `luckperms_suffix_element_<element>` | user + group suffix nodes, track-based elements, stacking definitions | hard |
| `luckperms_context_<key>` | current query contexts (server, world, etc.) | easy |
| `luckperms_groups` | user group nodes (direct + inherited) | easy |
| `luckperms_primary_group_name` | user primary group (from track or highest weight) | easy |
| `luckperms_has_permission_<node>` | user nodes (direct only, no wildcard) | easy |
| `luckperms_inherits_permission_<node>` | user nodes + group inheritance, no wildcard | medium |
| `luckperms_check_permission_<node>` | full permission calculator (wildcards, context, inheritance) | hard |
| `luckperms_in_group_<g>` | user group nodes (direct only) | easy |
| `luckperms_inherits_group_<g>` | user group nodes + group inheritance | medium |
| `luckperms_highest_group_by_weight` | user groups + group weights | medium |
| `luckperms_lowest_group_by_weight` | user groups + group weights | medium |
| `luckperms_on_track_<t>` | tracks (group order) + primary group | medium |
| `luckperms_has_groups_on_track_<t>` | tracks + user groups (direct + inherited) | medium |
| `luckperms_first_group_on_tracks_<tracks>` | tracks (ordered), user groups, ordering of tracks | medium |
| `luckperms_last_group_on_tracks_<tracks>` | tracks (reverse order), user groups | medium |
| `luckperms_expiry_time_<node>` | user nodes with expiry timestamps, time formatting | medium |
| `luckperms_inherited_expiry_time_<node>` | user + group nodes with expiry, inheritance | hard |
| `luckperms_group_expiry_time_<g>` | user group membership nodes with expiry | medium |

## 9. Open questions (UNVERIFIED, to resolve next)

1. Read `me.lucko.luckperms.common.placeholders.PlaceholderResolver` (LuckPerms core repo) to fix boolean strings, missing-value behaviour, and colour handling. Path on `master` was not found; try the core repo tags or a release branch.
2. Confirm the full list of prefix/suffix stacking element names (Prefix & Suffix stacking wiki page).
3. Confirm the time format returned by expiry placeholders.
4. Confirm whether LuckPerms core parses `%...%` in messages or meta.
5. Confirm the Vault mapping against the LuckPerms Vault hook source.
