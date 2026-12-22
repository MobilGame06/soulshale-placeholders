# Services expansions: `groups`, `economy`, `service`

Three built-in expansions talk to other plugins through the Soulshale host's standard contracts. All of them
are optional: no other plugin is required, and none of them is a dependency of any plugin. Code:
`src/expansions/services/`. Author `Soulshale`, version `0.1.0` (the crate version), persistent. The index of
all namespaces is [PLACEHOLDERS.md](../PLACEHOLDERS.md).

Placeholders listed by `/papi info`: `groups` 12, `economy` 14, `service` 17 (43 in total).

## How to read the tables

* **Needs**: `player` means an online player (in the snapshot) is required; `provider` names the optional
  contract the answer comes from. `-` means nothing.
* **Age**: provider answers are asked live on every request (the provider decides how fresh they are). Nothing
  here depends on `snapshot.refresh_ticks`, except that "is this player online" is read from the snapshot.
* **Unresolved** means the text stays as written. It is never replaced by an error text.
* The example outputs come from the unit tests with a fake provider, so they show the shape of the answers; your
  providers decide the actual values. `soulshale-perms` is the reference groups provider.

## Behaviour without a provider

The expansions are always registered, so they appear in `/papi list` and `/papi info` even when nobody provides
a contract. While a contract has no provider (or a provider call fails) a placeholder answers nothing: the text
stays as written, for example `%groups_prefix%`. Providers may come and go at runtime; the next request picks up
the change. `%service_groups_available%` and `%service_economy_available%` tell you whether one exists.

No provider is asked about a player who is offline or unknown to the snapshot, or about console text (no
player). Those placeholders stay unresolved. Placeholders that need no player (`%groups_all%`,
`%groups_group_prefix_<group>%`, `%economy_currency%`, `%economy_name%`, `%service_*%`) work without one.

A missing value is different from a missing provider: when a provider answers "none" (no prefix, unset meta
key, no primary group, an unknown group name for `group_prefix_`) the placeholder is the empty text.

Parameter names (`primary`, `balance`, ...) are case-insensitive. Group names, currency names and meta keys are
taken as written after the keyword (underscores are kept; case is kept for currency names and passed on for meta
keys); group names are matched ignoring case. A typed placeholder cannot contain white space, so a group named
`Build Team` is reachable through a nested placeholder that supplies the space.

## `groups` (contract: Groups, for example `soulshale-perms`)

12 placeholders. Values are asked "everywhere" (no world). Colour codes are returned as the provider has them
(for example `&c[Admin] `); `format.translate_colors` applies where the text is shown.

| Placeholder | Needs | Returns | Missing / unknown | Example |
|---|---|---|---|---|
| `%groups_primary%` | player, provider | The primary group | No provider, offline player: unresolved. A player with none: empty answer | `Admin` |
| `%groups_prefix%` | player, provider | The player's prefix | as above | `&c[Admin] ` |
| `%groups_suffix%` | player, provider | The player's suffix | as above | `!` |
| `%groups_meta_<key>%` | player, provider | The meta value; the key is everything after `meta_`, so `rank_color` works | An empty key: unresolved. An unset key: empty answer | `%groups_meta_rank_color%` gives `red` |
| `%groups_list%` | player, provider | The player's groups joined with `, ` | as `primary`; a player without groups gives an empty answer | `Admin, Default, Build Team` |
| `%groups_list_<separator>%` | player, provider | The same joined with the separator, kept as given (an empty separator joins with nothing) | as `list` | `%groups_list_\|%` gives `Admin\|Default\|Build Team` |
| `%groups_count%` | player, provider | Number of groups | as `list` | `3` |
| `%groups_in_<group>%` | player, provider | The yes/no word: the player is in the group (name compared ignoring case) | An empty group: unresolved | `%groups_in_admin%` gives `yes`; `%groups_in_mod%` gives `no` |
| `%groups_group_prefix_<group>%` | provider | A group's prefix (the group is looked up ignoring case) | An empty group name: unresolved. A group nobody knows: empty answer | `%groups_group_prefix_admin%` gives `&4A` |
| `%groups_group_suffix_<group>%` | provider | A group's suffix | as above | `bt` |
| `%groups_all%` | provider | Every group on the server joined with `, ` | No provider: unresolved | `Admin, Default, Build Team, Mod` |
| `%groups_all_<separator>%` | provider | The same joined with the separator | as `all` | `%groups_all_/%` gives `Admin/Default/Build Team/Mod` |

## `economy` (contract: Economy)

14 placeholders. The digits come from the contract (`fractional_digits`); when it reports "any" the setting
`format.number_decimals` is used (at most 15). A currency name is case sensitive and may contain `_`.

| Placeholder | Needs | Returns | Missing / unknown | Example |
|---|---|---|---|---|
| `%economy_balance%` | player, provider | Plain number with the provider's digits, trailing zeros removed | No provider, offline player or a NaN / infinite balance: unresolved | `1234567.5` |
| `%economy_balance_fixed%` | player, provider | The digits the contract reports, zeros kept | as above | `1234567.50` |
| `%economy_balance_formatted%` | player, provider | The provider's own formatting | The provider's `format` call fails: unresolved | `$1234567.5` |
| `%economy_balance_commas%` | player, provider | Like `fixed`, with `,` between thousands | as `balance` | `1,234,567.50` |
| `%economy_balance_<currency>%` | player, provider | Plain number of a named currency | An unknown currency (the provider errors) or an empty name: unresolved | `%economy_balance_gems%` gives `5` |
| `%economy_balance_fixed_<currency>%` | player, provider | `fixed` for the currency | as above | `5.00` |
| `%economy_balance_formatted_<currency>%` | player, provider | The provider's formatting for the currency | as above | `$5` |
| `%economy_balance_commas_<currency>%` | player, provider | `commas` for the currency | as above | `5.00` |
| `%economy_currency%` | provider | Name of the default currency (singular) | No provider: unresolved | `Dollar` |
| `%economy_currency_plural%` | provider | Plural of the default currency | as above | `Dollars` |
| `%economy_currency_<currency>%` | provider | Name of another currency | as above | `%economy_currency_gems%` gives `gems-one` |
| `%economy_currency_plural_<currency>%` | provider | Plural of another currency | as above | `gems-many` |
| `%economy_has_account%` | player, provider | The yes/no word | No provider, offline player: unresolved | `yes` |
| `%economy_name%` | provider | The economy's name | No provider: unresolved | `FakeEco` |

A negative balance prints with a minus (`-1234.5`, `-1,234.50`); `-0.001` with 2 digits prints `0.00`. A currency
named `fixed`, `commas` or `formatted` is reached as `balance_fixed_fixed` and so on. Huge balances print
without an exponent (`100000000000000000000`).

## `service` (diagnostics)

Needs: nothing. 17 placeholders. `<contract>` is `groups`, `economy`, `protection` or `placeholder`. These work
without any provider (an empty text, a count of 0, the "no" word); they are unresolved only when the host's
listing call fails.

| Placeholder | Returns | Example |
|---|---|---|
| `%service_placeholder_providers%` | The namespaces other plugins registered, each once, joined with `, ` | `perms, luckperms` |
| `%service_placeholder_provider%` | Plugin id that answers first for the placeholder contract, or empty | `soulshale-perms` |
| `%service_placeholder_providers_count%` | Number of placeholder providers (registrations, not unique namespaces) | `4` |
| `%service_placeholder_available%` | The yes/no word: at least one provider | `yes` |
| `%service_groups_provider%` | Plugin id of the groups provider that answers first, or empty | `soulshale-perms` |
| `%service_groups_providers%` | Plugin ids of all groups providers, `, ` joined | `soulshale-perms` |
| `%service_groups_providers_count%` | How many | `1` |
| `%service_groups_available%` | The yes/no word | `yes` |
| `%service_economy_provider%` | Plugin id of the economy provider that answers first, or empty | `eco-a` |
| `%service_economy_providers%` | Plugin ids of all economy providers | `eco-a, eco-b` |
| `%service_economy_providers_count%` | How many | `2` |
| `%service_economy_available%` | The yes/no word | `no` |
| `%service_protection_provider%` | Plugin id of the protection provider that answers first, or empty | an empty answer |
| `%service_protection_providers%` | Plugin ids of all protection providers | an empty answer |
| `%service_protection_providers_count%` | How many | `0` |
| `%service_protection_available%` | The yes/no word | `no` |
| `%service_economy_name%` | The economy's own name | `FakeEco` (unresolved without an economy) |

## Permission checks

There is no `%permission_has_<node>%`. The SDK's permission check needs a player handle and documents no thread
rule, and placeholders are resolved on any thread, so it is not called. Use the permission plugin's own
namespace (`%perms_has_<node>%`, see [PLACEHOLDERS.md](../PLACEHOLDERS.md)) or the permission check of your
command or plugin.

## Notes for implementers

`src/expansions/services/`: each file keeps its logic behind the small traits `GroupsSource`, `EconomySource`
and `ProvidersSource` (`mod.rs`), with the real SDK calls in `HostGroups`, `HostEconomy` and `HostProviders`;
the tests use fakes (`fakes.rs`).
