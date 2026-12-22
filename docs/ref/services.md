# Services expansions

Four built-in expansions talk to other plugins through the host's standard contracts. All of
them are optional: no other plugin is required, and none of them is a dependency of any
plugin.

## Behaviour without a provider

The expansions are always registered, so they appear in `/papi list` and `/papi info`
even when nobody provides a contract. While a contract has no provider (or a provider call
fails) a placeholder answers nothing: the text stays as written, for example `%groups_prefix%`.
It never prints an error text. Providers may come and go at runtime; the next request picks
up the change.

No provider is asked about a player who is offline or unknown to the snapshot, or about
console text (no player). Those placeholders stay unresolved. Placeholders that need no player
(`%groups_all%`, `%economy_currency%`, `%service_*%`) work without one.

A missing value is different from a missing provider: when a provider answers "none" (no
prefix, unset meta key, no primary group) the placeholder is the empty text.

Parameter names are case-insensitive. Group names, currency names and meta keys are taken
as written after the keyword (underscores and spaces are kept); group names are matched
ignoring case.

## `groups` (contract: Groups, for example `soulshale-perms`)

| Placeholder | Value |
|---|---|
| `%groups_primary%` | primary group |
| `%groups_prefix%`, `%groups_suffix%` | the player's prefix and suffix |
| `%groups_meta_<key>%` | meta value; the key is everything after `meta_`, so `rank_color` works |
| `%groups_list%`, `%groups_list_<sep>%` | the player's groups joined with `, ` or with `<sep>` |
| `%groups_count%` | number of groups |
| `%groups_in_<group>%` | boolean (configured words) |
| `%groups_group_prefix_<group>%`, `%groups_group_suffix_<group>%` | prefix or suffix of a group |
| `%groups_all%`, `%groups_all_<sep>%` | every group on the server |

Values are asked "everywhere" (no world). Colour codes are returned as the provider has
them; the usual `translate_colors` setting applies.

## `economy` (contract: Economy)

| Placeholder | Value |
|---|---|
| `%economy_balance%` | plain number, provider digits, trailing zeros removed |
| `%economy_balance_fixed%` | digits the contract reports (`[format] number_decimals` when it reports "any") |
| `%economy_balance_commas%` | like `fixed`, with `,` between thousands |
| `%economy_balance_formatted%` | the provider's own formatting |
| `%economy_balance_<currency>%` | plain number of a named currency; `balance_fixed_<c>`, `balance_commas_<c>`, `balance_formatted_<c>` too |
| `%economy_currency%`, `%economy_currency_plural%` | name of the default currency; `currency_<c>` and `currency_plural_<c>` for others |
| `%economy_has_account%` | boolean |
| `%economy_name%` | the economy's name |

A NaN or infinite balance is a broken provider and answers nothing. A currency named
`fixed`, `commas` or `formatted` is reached as `balance_fixed_fixed` and so on.

## `vault` (names of PlaceholderAPI's Vault expansion)

Answered over the groups and economy contracts so scripts written for Paper keep working:
`eco_balance` (whole units, cut not rounded), `eco_balance_fixed` (rounded to whole units),
`eco_balance_formatted`, `eco_balance_commas`, `prefix`, `suffix`, `group`, `rank`, `groups`,
`groupprefix`, `groupsuffix`, `rankprefix`, `ranksuffix` (decoration of the primary group),
`hasgroup_<group>`, `inprimarygroup_<group>`.

Unavailable: `vault_has_<permission>`. The SDK's permission check needs a player handle and
documents no thread rule, and placeholders are resolved on any thread, so it is not called.
For the same reason there is no `%permission_has_<node>%`. Use the permission plugin's own
namespace (`%perms_...%`) or the permission check of your command or plugin.

## `service` (diagnostics)

`%service_<contract>_provider%` (plugin id that answers first, or empty), `_providers`
(plugin ids, `, ` joined), `_providers_count`, `_available` (boolean), for `groups`, `economy`,
`protection` and `placeholder`. `%service_placeholder_providers%` lists the namespaces other
plugins registered, each once. `%service_economy_name%` is the economy's name.

## Notes for implementers

`src/expansions/services/`: each file keeps its logic behind the small traits `GroupsSource`,
`EconomySource` and `ProvidersSource` (`mod.rs`), with the real SDK calls in `HostGroups`,
`HostEconomy` and `HostProviders`; the tests use fakes (`fakes.rs`).
