# Soulshale SDK survey for a placeholder plugin

Scope: which data a placeholder expansion can read synchronously from any thread, without an
event context, through the Soulshale plugin SDK (`soulshale-plugin`) and its C ABI
(`soulshale-abi`). Also the services, commands, events, persistence and reload facilities the
plugin will need.

## Method and legend

- SDK checkout (base for every path below):
  `C:\Users\MobilGame06\.cargo\git\checkouts\soulshale-44bc0fc14e92fbc4\aacfa73`
  Short form used below: `crates/...` relative to that root, `docs/...` likewise.
- Line numbers were read from the checkout. Items marked **UNVERIFIED** were not confirmed in
  code or docs, or the claim rests on a reading I did not test.
- Thread rules come from the ABI owner annotation of each function (`crates/soulshale-abi/src/macros.rs:108-113`):
  - `[global]`: first parameter is `PluginId`, thread-safe, answered by the server, callable
    from any thread after `load`. This is the only class a placeholder provider can use freely.
  - `[read(x)]` / `[write(x)]`: first parameter `Ctx`; only valid in a callback whose owner owns
    subject `x`; otherwise `WRONG_OWNER` (`crates/soulshale-abi/src/lib.rs:35-42`).
  - `[host]`: answered by the host itself (registration, scheduling, events, config, services,
    permissions). Thread behaviour is not stated in the ABI; see the UNVERIFIED list.
- Placeholder providers run on any thread and "read no world"
  (`crates/soulshale-plugin/src/services.rs:1-5`, `:104-108`; `docs/plugins-providers.md:177-179`).
  So the table below is the decisive part: **AVAILABLE** means a `[global]` read exists.
  **NOT FROM ANY THREAD** means a `[read(...)]` Ctx call is the only read; a cache is needed.

## 1. Players

Player handle: `crates/soulshale-plugin/src/player.rs:17-20` (`Player(Uuid)`, `Copy`, usable from
any thread). Read calls are on `Player` (no Ctx). `PlayerMut` (`player.rs:231`) is the Ctx variant.

| Data | Available from any thread | How / signature | ABI and owner | Cost and notes |
|---|---|---|---|---|
| UUID | yes | `Player::new(uuid)`; `Player::uuid(&self) -> Uuid` (`player.rs:38`, `:56`) | none, value | free |
| Name | yes | `Player::name(&self) -> Result<String>` (`player.rs:61`) | `players::name` `[global]` (`crates/soulshale-abi/src/players.rs:429`) | host call, one string |
| UUID by name (online) | yes | `Player::find(name: &str) -> Result<Player>` (`player.rs:51`) | `players::find` `[global]` (`players.rs:427`) | online players only, case-insensitive |
| UUID by name (offline, cached) | yes | `OfflinePlayer::find(name) -> Result<(OfflinePlayer, String)>` (`crates/soulshale-plugin/src/offline.rs:85`) | `players::find_known` `[global]` (`players.rs:643`) | user cache, op, whitelist, ban lists; no service request |
| Display name (chat name) | **write only** | `set_display_name` `[global]` (`players.rs:569`); no getter in ABI | UNVERIFIED for a getter | keep the value yourself if needed |
| Ping / latency | yes | `Player::info(&self) -> Result<PlayerInfo>` (`player.rs:66`), field `ping: i32` in ms (`crates/soulshale-abi/src/players.rs:235-246`) | `players::info` `[global]` (`players.rs:431`) | same call also gives game mode, op level, world |
| Game mode | yes | `PlayerInfo.game_mode: u32` (`players.rs:241`) from `info()` | `[global]` | ids from `abi::game_mode` |
| Operator level | yes | `PlayerInfo.op_level: u32` (`players.rs:243`) from `info()` | `[global]` | 0 for none |
| Is op (boolean) | yes | `OfflinePlayer::of(uuid).is_op() -> Result<bool>` (`offline.rs:177`) | `access_get` `[global]` (`crates/soulshale-abi/src/server.rs:84`) | |
| Health, food, saturation, XP level and progress, flying, sneaking, sprinting | **NOT FROM ANY THREAD** | `PlayerMut::health()`, `food()`, `xp_level()`, `flying()`, `sneaking()`, `sprinting()` via `props` (`crates/soulshale-plugin/src/props/player.rs:14-60`, `props/entity.rs:14`, `:87`, `:92`) | `entities::get` `[read(entity)]` (`crates/soulshale-abi/src/entities.rs:1065`) | needs `Ctx` on the owner |
| Movement state flags (sprint, sneak, fly, swim, ground) | **NOT FROM ANY THREAD** | `PlayerMut::state() -> Result<PlayerState>` (`player.rs:275`); flags in `player_flag` (`crates/soulshale-abi/src/players.rs:51-75`) | `players::state` `[read(player)]` (`players.rs:467`) | flags `FLYING`, `AWAITING_TELEPORT` only with `DETAILED` |
| Position (feet), eye, yaw, pitch, world, alive, spectator | yes | `Player::position(&self) -> Result<PlayerPosition>` (`player.rs:205`); struct `PlayerPosition` `pos`, `eye`, `yaw`, `pitch`, `world: WorldHandle`, `flags` (`crates/soulshale-abi/src/players.rs:364-381`) | `players::position` `[global]` (`players.rs:561`) | "at most one tick old" (`players.rs:557-560`) |
| Positions of all players | yes | `Player::positions() -> Result<Vec<PlayerPosition>>` (`player.rs:210`) | `players::positions` `[global]` (`players.rs:563`) | one call |
| World / dimension name | yes (via handle) | `PlayerInfo.world` or `PlayerPosition.world` (a `WorldHandle`), then `World::info(\|i\| ...)` (see section 2) | `worlds::info` `[global]` (`crates/soulshale-abi/src/worlds.rs:549`) | see section 2 for names |
| Yaw / pitch | yes | `PlayerPosition.yaw`, `.pitch` (f32, degrees) | `[global]` | |
| Item in hand (main hand) | **NOT FOUND** | no `[global]` getter in ABI; `selected_slot` is `[read]` through props (`props/player.rs:57-60`); `menu_slot` is `[read(player)]` for open menus only (`crates/soulshale-abi/src/inventories.rs:171`) | UNVERIFIED for a non-Ctx route | use an event-fed cache (`PlayerItemHeld`, `event/kinds.rs:154`) |
| Item-use hand | yes | `Player::item_use_hand() -> Result<Option<u32>>` (`player.rs:71`) | `players::item_use_hand` `[global]` (`players.rs:638`) | |
| IP address | yes | `Player::client(f)` closure gives `ClientInfo.address` (`player.rs:76`, `crates/soulshale-abi/src/players.rs:248-273`) | `players::client` `[global]` (`players.rs:433`) | address is `ip:port` |
| Client brand | yes | `ClientInfo.brand` (`players.rs:264`) | `[global]` | empty when none sent |
| Client version name, protocol | yes | `ClientInfo.version`, `ClientInfo.protocol` (`players.rs:253`, `:263`) | `[global]` | per player; server's own see section 2 |
| Client edition (Java/Bedrock), input mode | yes | `ClientInfo.edition`, `input_mode`, `device_os` (`players.rs:252-261`) | `[global]` | |
| Locale | **event only** | `event::PlayerLocaleChange` (`crates/soulshale-plugin/src/event/kinds.rs:372`; record `LocaleChangeEvent` `crates/soulshale-abi/src/events/player.rs:585`) | event on the player's owner | store the value in your own cache |
| View distance (client's) | **event only** | `event::PlayerClientOptions` (`event/kinds.rs:422`); record `ClientOptionsEvent.view_distance` (`crates/soulshale-abi/src/events/client.rs:45-53`) | event | |
| Own view distance (server setting) | NOT FROM ANY THREAD | `PlayerMut::view_distance()` (`props/player.rs:118-123`) | `[read]` | |
| Online time (session), first/last played, last login, last seen | yes | `OfflinePlayer::of(uuid).play_times() -> Result<Option<PlayTimes>>` (`offline.rs:130`); fields `first_played`, `last_played`, `last_login`, `last_seen` in ms since epoch (`crates/soulshale-abi/src/players.rs:343-361`) | `players::play_times` `[global]` (`players.rs:537`) | reads the saved data file on the calling thread (`players.rs:535-537` doc); keep out of hot paths |
| Session time (own clock) | yes | your own `Instant`/`SystemTime` from `PlayerJoin` (`event/kinds.rs:15`) | std | |
| Playtime statistic (`minecraft:play_time`) and any statistic | **NOT FROM ANY THREAD** | `PlayerMut::statistic(&self, name) -> Result<i32>` (`player.rs:300`) | `players::statistic` `[read(player)]` (`players.rs:471`) | Ctx required; `PlayerStatistic` event exists (`event/kinds.rs:182`) |
| Has permission | UNVERIFIED | `Player::has_permission(&self, node) -> Result<bool>` (`player.rs:183`) | `commands::has_permission` `[host]` (`crates/soulshale-abi/src/commands.rs:367`) | ABI gives no thread rule; host implementation not checked |
| Flying | NOT FROM ANY THREAD | `PlayerMut::flying()` (`props/player.rs:39-42`) and `state()` flags | `[read]` | event `PlayerToggleFlight` (`event/kinds.rs:145`) for a cache |
| Sneaking / sprinting | NOT FROM ANY THREAD | `sneaking()`, `sprinting()` (`props/entity.rs:87-92`) | `[read]` | events `PlayerToggleSneak` (`event/kinds.rs:127`), `PlayerToggleSprint` (`:136`) |
| Online player list | yes | `Player::online() -> Result<Vec<Player>>` (`player.rs:43`) | `players::online` `[global]` (`players.rs:424`) | allocates a Vec per call |
| Known players (offline included) | yes | `OfflinePlayer::all() -> Result<Vec<(OfflinePlayer, String)>>` (`offline.rs:79`) | `players::known` `[global]` (`players.rs:612`) | reads the players folder on each call |
| Profile properties (skin) | yes | `players::profile_properties` `[global]` (`players.rs:575`) | only raw, via `raw::players` | |

Notes on players:
- The player handle is `Copy` and `Send`, so the placeholder closure can keep one.
- `Player::send`, `action_bar`, `title`, `tab_list`, `kick` are writes, `[global]` as well
  (`player.rs:86-170`).

## 2. Server and worlds

| Data | Available from any thread | How / signature | ABI and owner | Cost and notes |
|---|---|---|---|---|
| Online count, max players | yes | `server::stats() -> Result<ServerStats>` (`crates/soulshale-plugin/src/server.rs:15`); fields `online: u32`, `max_players: u32` (`crates/soulshale-abi/src/server.rs:38-53`) | `server::stats` `[global]` (`crates/soulshale-abi/src/server.rs:76`) | one host call |
| TPS | yes | `ServerStats.tps: f64` (over the last 100 ticks) | `[global]` | |
| MSPT | yes | `ServerStats.mspt: f64` | `[global]` | |
| Tick number | yes | `ServerStats.tick: u64` | `[global]` | |
| Tick rate | yes | `ServerStats.tick_rate: f64` | `[global]` | |
| Per-tick durations | yes | `server::tick_times` (`crates/soulshale-abi/src/server.rs:136`) | `[global]` | 100 entries, ns |
| MOTD | **set only** | `server::set_motd(&Text)` (`server.rs:20`) | `[global]` (`server.rs:78`) | no getter in ABI; keep your own copy (UNVERIFIED for a `server.properties` getter) |
| Version name of the server | **NOT FOUND** | none in `crates/soulshale-abi`. Only `network::protocol_version` `[host]` (`crates/soulshale-abi/src/network.rs:229`) gives the protocol number | UNVERIFIED for a version name | |
| Protocol version (server) | host only | `protocol_version(plugin) -> i32` `[host]` (`network.rs:229`) | `[host]` | thread rule not stated |
| Uptime | **NOT FOUND** | none in ABI. Approximation: `Instant` set in `Plugin::enable` (std) | std | state the approximation in docs |
| Memory (process or heap) | **NOT FOUND** | no ABI or SDK call; the host's allocator stats are not exported | std has no RSS API | a third-party crate would be needed; you said no chrono, so not added |
| Player list | yes | `Player::online()` (section 1) | `[global]` | |
| Worlds list | yes | `World::all() -> Result<Vec<World>>` (`crates/soulshale-plugin/src/world.rs:40`) | `worlds::list` `[global]` (`crates/soulshale-abi/src/worlds.rs:547`) | returns loaded and unloaded worlds (`worlds.rs` doc "loaded or not"); filter by `WorldInfo.flags & world_flag::LOADED` |
| World name and dimension | yes | `World::info(&self, f: impl FnOnce(&WorldInfo)) -> Result<()>` (`world.rs:83`); `WorldInfo.dimension` (`minecraft:overworld`, `worlds.rs:297-298`) and `WorldInfo.folder` (folder name, `worlds.rs:299-300`) | `worlds::info` `[global]` (`worlds.rs:549`) | **correction**, see section 11 |
| World from name | yes | `World::find(name: &str) -> Result<World>` (`world.rs:48`) | `worlds::find` `[global]` (`worlds.rs:551`) | |
| Players per world | yes | `Player::positions()` (section 1), group by `PlayerPosition.world` | `[global]` | count of players in a world; cost O(players) |
| World time of day | yes | `World::time(&self) -> Result<i64>` (`world.rs:98`) | `worlds::time` `[global]` (`worlds.rs:565`) | ticks; `set_time` is a write |
| Weather | yes | `World::weather(&self) -> Result<WeatherInfo>` (`world.rs:108`); `WeatherInfo { weather, rain_time, thunder_time, clear_time, raining, thundering }` (`worlds.rs:315-331`) | `worlds::weather` `[global]` (`worlds.rs:570`) | the weather is the server's, same in all worlds (`worlds.rs:570` doc) |
| Difficulty | **NOT FROM ANY THREAD** | `WorldMut::prop(world_prop::DIFFICULTY)` (`crates/soulshale-abi/src/worlds.rs:683`) | `worlds::prop` `[read(world)]` | cache it; events `DIFFICULTY_CHANGE` mentioned at `worlds.rs:30-32` |
| Game time (ticks since start) | NOT FROM ANY THREAD | `game_time(ctx, world)` `[read(world)]` (`worlds.rs`, "Since 1.2") | `[read]` | |
| Game rule value | yes | `World::game_rule(&self, rule: &str) -> Result<String>` (`world.rs:118`) | `worlds::game_rule` `[global]` (`worlds.rs:575`) | returns the `/gamerule` text |
| Spawn | NOT FROM ANY THREAD | `WorldMut::spawn_point()` (`world.rs:395`) | `[read(world)]` | |
| View / simulation distance | yes | `worlds::view_distance`, `simulation_distance` `[global]` | raw only (`crates/soulshale-abi/src/worlds.rs`) | |
| Server-wide rule from `soulshale.toml` | yes | `data::server_rule(name) -> Result<String>` (`crates/soulshale-plugin/src/data.rs:78`), TOML text | `data::server_rule` `[global]` (`crates/soulshale-abi/src/data.rs:279`) | `soulshale.toml` rules only, not `server.properties` |

## 3. Time and date

- Only std is needed: `std::time::SystemTime::now().duration_since(UNIX_EPOCH)` for wall clock
  (ms since epoch, the same unit as `PlayTimes`, `players.rs:343-361`), `std::time::Instant`
  for durations. No chrono.
- Formatting a date from epoch milliseconds needs your own small code (civil date from days).
- Game time: `World::time()` (ticks of the day) and `ServerStats.tick` (ticks since start),
  both `[global]`.

## 4. Scheduler

Module `crates/soulshale-plugin/src/scheduler.rs`:

- `scheduler::run_on(owner: Owner, delay_ticks: u64, f: impl FnOnce(&Ctx<'_>) -> Result<()> + Send + 'static) -> Result<TaskId>` (`scheduler.rs:84`)
- `scheduler::every(owner: Owner, delay_ticks: u64, period_ticks: u64, f: impl Fn(&Ctx<'_>) -> Result<()> + Send + Sync + 'static) -> Result<TaskId>` (`scheduler.rs:114`)
- `scheduler::run_async(f: impl FnOnce() + Send + 'static) -> Result<TaskId>` (`scheduler.rs:126`) runs on `Owner::Background` (no game state)
- `TaskId::cancel(self) -> Result<()>` (`scheduler.rs:29`)
- `scheduler::owner_of_entity(entity: Uuid) -> Result<Owner>` (`scheduler.rs:134`)
- `Owner` enum (`crates/soulshale-plugin/src/ctx.rs:66-80`): `Global` (server-wide state, owns
  no world), `Exclusive`, `World(WorldHandle)`, `Region(WorldHandle, BlockPos)`,
  `Entity(Uuid)`, `Background`.

Use for the placeholder data path: `every(Owner::Global, ...)` refreshes a shared cache of the
`[read]` values (health, food, XP, flying, sneaking, sprinting, difficulty, held item).
Those reads need `Ctx` on the entity's or world's owner, so the task must run per owner, for
example `run_on(Owner::Entity(uuid), 0, ...)` for each player. Global-owner tasks cannot read
player state. UNVERIFIED: whether `Owner::Global` tasks run every tick.

Plugin lifecycle owners: `enable` and `disable` run on the global owner, `EXCLUSIVE_LIFECYCLE`
moves them to every world (`crates/soulshale-plugin/src/lib.rs`, trait `Plugin`;
`docs/plugins-concepts.md:40-44`).

## 5. Data persistence, configuration, files

- `data_dir() -> Result<PathBuf>` (`crates/soulshale-plugin/src/data.rs:73`); the folder is
  `plugins/<id>/` (`docs/plugins.md:103`). Backed by `lifecycle::data_dir` `[host]`
  (`crates/soulshale-abi/src/lifecycle.rs:37`).
- Config: `Load::config(defaults: &str) -> Result<crate::Config>` (`crates/soulshale-plugin/src/load.rs:67`).
  It writes `defaults` to `config.toml` when the file is missing (`crates/soulshale-abi/src/data.rs:260-262`).
  Read methods on `Config` (`data.rs:16-69`): `string(key)`, `string_or(key, default)`, `int`,
  `float`, `bool`, `bool_or`, `text(key)` (MiniMessage), `toml(key)`, `set(key, toml)`, `save()`.
  Keys are dotted paths. All of these are `[host]` (`crates/soulshale-abi/src/data.rs:262-276`);
  the host reads the table under a mutex (`crates/soulshale-plugin-host/src/api/data.rs:63-68`).
  Whether that counts as "any thread" is UNVERIFIED by the ABI contract.
- File access: no SDK API beyond std. The `uses = ["files"]` key in `plugin.toml` is only
  shown to the admin, not enforced (`docs/plugins.md:110`).
- Saved data of offline players: `OfflinePlayer::saved_data()` and `save_data(nbt)`
  (`offline.rs:150-156`), NBT bytes.
- `services::register_placeholders` and the other services persist nothing.

## 6. Reload

- Plugin config is read at `load`. No event tells a plugin that `config.toml` changed. A plugin
  must re-read it itself (for example with a `/papi reload` command that calls `config.save()`
  and re-reads, or the `Config` set/save methods).
- `/soulshale reload config` reloads `soulshale.toml` only (the server config, not plugin
  config): `crates/soulshale-server/src/commands/soulshale_cmd.rs:939-952`.
- `/soulshale plugins reload [<plugin>]`: a restart for hosted (Paper/Spigot) plugins. Native
  plugins are refused with "Native plugins load when the server starts: restart it"
  (`crates/soulshale-server/src/commands/plugin_manager.rs:67-70`). Restart mechanics in
  `crates/soulshale-plugin-host/src/restart.rs:1-12`.
- Native development reload: `plugins.development = true` and `soulshale plugin reload <id>`
  loads a new build; `Plugin::save_state` and `restore_state` carry state
  (`docs/plugins.md:125-128`; host check `crates/soulshale-plugin-host/src/lib.rs:1136-1144`).
  Without `plugins.development` the server must be restarted.
- Lifecycle events for plugins: `PLUGIN_ENABLE` (`0xA09`, `crates/soulshale-abi/src/events/kinds.rs:765`) and `PLUGIN_DISABLE`, record `PluginStateEvent` with the plugin id and version (`crates/soulshale-abi/src/events/server.rs:109-116`).

## 7. Commands

Module `crates/soulshale-plugin/src/command.rs`.

- Builder (`Command<P, M>`):
  - `Command::literal(name: &str) -> Self` (`command.rs:265`)
  - `Command::argument(name: &str, ty: ArgType) -> Self` (`command.rs:270`)
  - `.then(child: Command<P, M>) -> Self` (`:276`)
  - `.requires_level(level: u8) -> Self` (`:283`, operator level 0 to 4)
  - `.requires(node: &str) -> Self` (`:290`, permission node)
  - `.executes(f: Fn(M::This<'_>, &Ctx<'_>, &Invocation<'_>) -> Result<i32>) -> Self` (`:298`); the error message goes to the sender
  - `.suggests(f: Fn(M::This<'_>, &Ctx<'_>, &SuggestRequest<'_>) -> Result<Vec<String>>) -> Self` (`:308`)
- Registration: `load.command(command) -> Result<()>` (`crates/soulshale-plugin/src/load.rs:57`);
  the ABI accepts trees after `load` too (`crates/soulshale-abi/src/commands.rs:353-355`, `add` `[host]` at `:356`).
- **Aliases: none in the SDK or the ABI `CommandSpec`** (`commands.rs:228-246`). For `/papi` and
  `/placeholder`, register two top-level literal trees. The ABI says a top-level name of an
  earlier plugin is skipped (`commands.rs:353-355`).
- `ArgType` (`command.rs:43-160`): `Bool`, `Integer { min, max }`, `Long { min, max }`,
  `Float { min, max }`, `Double { min, max }`, `Word`, `String`, `GreedyString`, `Player`
  (online player or selector), `Players`, `BlockPos`, `Entity`, `Entities`, `Vec3`, `Rotation`,
  `Identifier`, `BlockState`, `ItemStack`, `Component`, `NbtCompound`, `GameMode`, `Time`, `Uuid`,
  `World`, `FinePosition`, `Resource(&str)`, `ResourceKey(&str)`, `NamedColor`, `HexColor`,
  `ItemPredicate`, `BlockPredicate`, `IntegerRange`, `DoubleRange`, `SignedMessage`,
  `ScoreboardDisplaySlot`, `ObjectiveCriteria`, `Angle`, `Axes`, `ColumnBlockPos`,
  `ColumnFinePosition`, `PlayerProfiles`, `TemplateMirror`, `TemplateRotation`, `Heightmap`,
  `EntityAnchor`, `Style`. There is no offline-player argument type: take a `Word` and
  resolve it with `OfflinePlayer::find`.
- Invocation (`command.rs:635-676`): `line() -> &str`, `player() -> Result<Player>` (errors for
  non-players), `reply(&Text) -> Result<()>` (to the player, or logged for the console),
  `sender() -> Sender` (`command.rs:609`, through the `args_api!` macro).
- Sender (`command.rs:481-489`): `enum Sender { Console, Player(Uuid), CommandBlock(WorldHandle, Vec3), Entity(Uuid) }`.
- Argument getters (`command.rs:547-600`): `bool`, `int`, `float`, `string`, `players`,
  `entities`, `block_pos`, `vec3`, `world_arg`, `range`, plus `world()`, `position()`.
- Running commands: `run_console(line: &str) -> Result<()>` (`command.rs:711`, `[global]` at
  `commands.rs:358`), `update(player: Uuid)` resends the tree (`command.rs:716`).
- Permissions: `load.permission(node, PermissionDefault::{False, True, Op, NotOp})`
  (`load.rs:62`); `Player::has_permission` (`player.rs:183`).

### Messages: Text

`crates/soulshale-plugin/src/text.rs`:

- `Text::plain(text)` (`:26`), `Text::json(component)` (`:34`), `Text::mini(markup)` (`:49`, MiniMessage),
  `Text::legacy(text)` (`:58`, `&` codes), `Text::legacy_section(text)` (`:63`, `§` codes).
- `text!` macro (`:205`) = `Text::mini(&format!(...))`.
- Players: `Player::send(impl Into<Text>)` (`player.rs:86`), `action_bar` (`:91`), `title` (`:96`).
- MiniMessage caution: a placeholder value that contains `<` will be read as a tag. Escape it
  as `\<` before `Text::mini` (`text.rs:49-56` says `\<` is a literal `<`). No escape helper
  was found in the SDK (UNVERIFIED that none exists in `text/mini.rs`).

## 8. Events, chat, tab list, scoreboard, boss bar, signs, lore

Module `crates/soulshale-plugin/src/event/`. A handler is registered with
`load.on::<event::X>().priority(p).handle(|plugin, ctx, e| ...)` (`crates/soulshale-plugin/src/load.rs:30`, `:150-157`).
Handlers run on the owner of the event's subject (`docs/plugins-concepts.md:33-34`).

| Event | Kind (`event/kinds.rs`) | Record and methods | Notes |
|---|---|---|---|
| Join | `PlayerJoin` (`:15`) | `PlayerJoinEvent` (`event/records/player.rs:14`): `player()`, `name()`, `world()`, `message()`, `set_message(&Text)` (`:42-62`) | join message rewrite possible |
| Quit | `PlayerLeave` (`:24`) | same record | |
| Login (before join) | `PlayerLogin` (`:35`) | `LoginEvent`: `player`, `name`, `address`, `message`, `set_message`, `set_profile` (`player.rs:94-147`) | global owner |
| Pre-login | `PlayerPreLogin` (`:525`) | | runs on a login thread |
| Chat | `PlayerChat` (`:44`) | `PlayerTextEvent` (`player.rs:156`): `player()`, `name()`, `text()`, `set_text(&Text)` (`:194-201`), `recipients()`, `receives()` | cancellable |
| Command | `PlayerCommand` (`:53`) | same record, text without `/` | |
| Server command | `ServerCommand` (`:502`), `UnknownCommand` (`:512`) | | |
| Client options | `PlayerClientOptions` (`:422`) | `ClientOptionsEvent` | locale, view distance (see section 1) |
| Locale | `PlayerLocaleChange` (`:372`) | `LocaleChangeEvent` (`crates/soulshale-abi/src/events/player.rs:585`) | |
| Sneak, sprint, flight, held item | `PlayerToggleSneak` `:127`, `PlayerToggleSprint` `:136`, `PlayerToggleFlight` `:145`, `PlayerItemHeld` `:154` | | cache feeders |
| Statistics, game mode, world change | `PlayerStatistic` `:182`, `PlayerGameModeChange` `:293`, `PlayerChangeWorld` `:284` | | cache feeders |

### Outgoing chat

- Per message: `PlayerTextEvent::set_text(&Text)` (`player.rs:201`). The chat message text can
  be rewritten here, before recipients get it.
- Per viewer rendering: `PlayerTextEvent::set_renderer(&mut self, ctx, render: ChatRenderFn)`
  (`crates/soulshale-plugin/src/event/chat.rs:55-74`), with
  `type ChatRenderFn = fn(&Ctx<'_>, &ChatRender<'_>) -> Option<Text>` (`chat.rs:14`).
  `ChatRender` gives `viewer()`, `player()`, `name()`, `display_name()`, `message()` (`chat.rs:23-47`).
  Returns `None` to keep the server's line. The last renderer set wins.

### Tab list

- Header and footer of one player: `Player::tab_list(&self, header: &Text, footer: &Text)` (`player.rs:116`); `[global]` (`players.rs:441`).
- Name shown in the player list for everyone: `Player::set_list_name` is not on `Player`; use
  `PlayerView::set_list_name(&Text)` (`crates/soulshale-plugin/src/view.rs:321`) or
  `raw::players::set_list_name` (`players.rs:515`, `[global]`).
- Per-viewer tab entries: `PlayerView::tab_entry(&TabEntry)` (`view.rs:296`); `TabEntry::new(uuid, name)` (`view.rs:743`), `.display_name(Text)` (`:807`), `.order(i32)` (`:814`). `PlayerView` is one or several viewers (`view.rs:30-33`).

### Scoreboard (`crates/soulshale-plugin/src/scoreboard.rs`)

Global, usable from any thread (ABI `[global]`, `crates/soulshale-abi/src/scoreboard.rs`):

- `Board::new() -> Result<Board>` (`:660`); `Board::show(&self, player: Uuid)` (`:677`); `Board::show_main(player: Uuid)` (`:667`).
- `Board::objective(&self, name: &str, display: impl Into<Text>) -> Result<()>` (`:682`); `Board::display(&self, objective, slot: DisplaySlot)` (`:713`).
- `Board::set_score(&self, objective, holder: &str, value: i32)` (`:723`), `set_score_with` (`:729`), `reset_score` (`:750`).
- `Board::team(&self, name, options: &TeamOptions)` (`:755`).
- `Objective::add(name, criterion, display) -> Result<Objective>` (`:318`); `Objective::set_display(&self, display: impl Into<Text>, render: RenderType)` (`:395`); `set_score_display(holder, Option<&Text>)` (`:445`) for a per-holder display text, which is the usual place for placeholder text.
- `Team::set_prefix(&self, &Text)` (`:594`), `set_suffix` (`:599`), `set_display` (`:589`).
- `holders() -> Result<Vec<String>>` (`:457`).

A sidebar with live placeholders: a periodic `scheduler::every(Owner::Global, ...)` calls
`resolve_placeholders` for each line and calls `set_display`/`set_score_display`. Scoreboards
are global, so the task needs no per-world owner.

### Boss bar (`crates/soulshale-plugin/src/bossbar.rs`)

- Global bar: `BossBar::new(name: impl Into<Text>, progress: f32, color: BarColor, style: BarStyle) -> Result<BossBar>` (`:157`), with `set_name(impl Into<Text>)` (`:222`), `set_progress` (`:228`), `show(&[Uuid])` (`:248`), `hide` (`:253`).
- Keyed bar (persistent, by key): `KeyedBossBar::create(key, name) -> Result<KeyedBossBar>` (`:289`), `set_name(&self, name)` (`:362`), `show(player)` (`:377`).
- Entity bar: `EntityBar` (`:406`), per entity and needs Ctx (`crates/soulshale-abi/src/bossbars.rs:132-139`, `[read]`/`[write]`).
- Boss bar text with placeholders: `set_name` with the resolved `Text`. Global, so any thread.

### Signs

- Per-viewer sign text: `PlayerView::sign(&self, pos: BlockPos, sign: &Sign) -> Result<()>` (`view.rs:113`); `Sign::front(lines: impl IntoIterator<Item = Text>)` and `.back(...)`, `.color`, `.glowing`, `.hanging` (`view.rs:344-374`).
- Editing a world's sign: block entity writes (`crates/soulshale-plugin/src/block_entity.rs:169-205`, `sign_side`, `sign_waxed`), with `WorldMut` on the owner.

### Items and lore

- `ItemMeta::name(impl Into<Text>)` (`crates/soulshale-plugin/src/item/meta.rs:68`), `item_name` (`:75`), `lore<T: Into<Text>>(lines: impl IntoIterator<Item = T>)` (`:82`).
- Item stack handles are global (`crates/soulshale-abi/src/items.rs:17-89`, `create`, `set_component`, `set_data`, `[global]`). Placeholder-driven lore is a write, so it runs from any thread with an item handle.

## 9. Services and placeholders

### 9.1 Placeholder API (`crates/soulshale-plugin/src/services.rs`)

- `enum ServicePriority { Lowest, Low, Normal, High, Highest }` (`services.rs:41-55`).
- `register_placeholders(namespace: &str, priority: ServicePriority, f: impl Fn(Option<Uuid>, &str) -> Option<String> + Send + Sync + 'static) -> Result<()>` (`services.rs:104-146`)
  - `f(player, params)`: `player` is `None` when no player is given; `params` is what follows `<namespace>_`; `None` means "not mine" and the text stays.
  - The closure runs on any thread, several at once. Must be `Send + Sync`.
- `unregister_placeholders(namespace: &str) -> Result<()>` (`services.rs:148`).
- `resolve_placeholders(player: Option<Uuid>, text: &str) -> Result<String>` (`services.rs:154`), `%ns_params%`.
- `resolve_bracket_placeholders(player: Option<Uuid>, text: &str) -> Result<String>` (`services.rs:159`), `{ns_params}`.
- `placeholder(namespace: &str, params: &str, player: Option<Uuid>) -> Result<Option<String>>` (`services.rs:164`), one value.
- ABI: `placeholder_register` `[host]` (`crates/soulshale-abi/src/services.rs:321`), `placeholder_unregister` (`:323`), `placeholder_resolve(plugin, player: Opt<Uuid>, text: Str, flags: u32) -> Str` `[host]` (`:327`), `placeholder_value(...)` `[host]` (`:329`). Flag `placeholder_flag::BRACKETS` (`abi services.rs` consts, `BRACKETS = 1`).
- Type `PlaceholderFn` (`crates/soulshale-abi/src/services.rs:14-22`): resolves into a byte sink; `NOT_FOUND` means no such placeholder.

Example from the SDK docs (`docs/plugins-providers.md:188-199`, `crates/soulshale-plugin/src/services.rs:9-23`).

### 9.2 Host rules (exact, from code)

Source: `crates/soulshale-plugin-host/src/services.rs` and `crates/soulshale-plugin-host/src/api/services.rs`.

- **Namespace validation**: 1 to 64 bytes, ASCII letters, digits, `-` and `.` only; no `_`.
  Stored and matched in lower case (`services.rs:273-280`). Registration of a bad namespace
  is refused with "invalid placeholder namespace" (`api/services.rs:185-190`).
- **Parsing** (`services.rs:286-320`, `replace`): scan for the head character (`%` or `{`),
  find the next tail character, inner text = between them.
  - If the inner text is empty before the first `_`, or contains a space, the head is kept and
    scanning continues after it (`:303-307`). Example: `"100% sure %player_x"` stays as it is
    (`services.rs:359-362` test).
  - `split_once('_')`: namespace is the text before the first `_`, params the rest, which may
    contain further `_` (`services.rs:302`). `%player_a_b%` gives params `a_b`.
  - The namespace is lower-cased for lookup (`:309`). Params are passed **as typed**, case kept.
  - A missing tail leaves the rest of the text as it is (`:297-300`).
- **Unresolved placeholders** stay exactly as written, including the head and tail
  (`services.rs:316-320`; test `:365-368`).
- **Single pass, no rescan**: the value a provider returns is inserted and never scanned again
  (`services.rs:309-312`, `rest` continues after the tail). So `%a%` returning `%b%` gives `%b%`.
  Nested resolution is therefore done by the caller, not by the host.
- **One provider per namespace**: `placeholder()` asks only the first provider of the namespace
  (`api/services.rs:73-86`, `ordered` vs `first` at `services.rs:103-115`). Priority picks it,
  equal priorities pick the later registration (`services.rs:52-66` and the `ServicePriority`
  docs). If that provider returns `NOT_FOUND`, the result is "not resolved". **No fallthrough
  to a lower-priority provider.**
- **Re-registration**: a plugin's later registration of the same namespace replaces its own
  earlier one (`services.rs:57-63` `add`, `:161-175` `provider`).
- **Text size**: `placeholder_resolve` refuses text longer than 1 MiB with `LIMIT`
  (`api/services.rs:30`, `:208-210`).
- **Re-entrancy inside a provider**: a provider may call `resolve_placeholders` or `placeholder`
  again. The provider is called without any plugin lock (`crates/soulshale-plugin-host/src/lib.rs:482-488`,
  "without the plugin lock"), and the provider list lock is only held to copy the provider out
  (`services.rs:29-43`, `:88-101`). So no deadlock from the list.
- **Recursion limit**: none is enforced for provider calls. `call_provider` binds the result of
  `crash::enter(self.tag, true)` to `_entered` and calls `f()` regardless of a refusal
  (`crates/soulshale-plugin-host/src/lib.rs:484-488`; `crash.rs:120-140` would refuse depth
  8 for other calls, `crates/soulshale-abi/src/lib.rs:530` `MAX_CALL_DEPTH = 8`). A provider
  whose value refers to its own placeholder recurses without bound until the stack overflows.
  Guard it yourself, for example with a thread-local depth counter that stops at 4.
  (Code reading, not tested: UNVERIFIED in a running server.)
- **Debug-build check**: `lockcheck::assert_free` fails in debug builds when a provider runs while
  this thread holds a host lock (`crates/soulshale-plugin-host/src/lockcheck.rs:70-86`). Do not
  call `resolve_placeholders` from inside a host callback that holds a lock (rare).
- **Concurrency**: providers run on any thread, outside the plugin's serialized lock
  (`lib.rs:482-484`). A `Plugin` (serialized) is still never called twice at once, but its
  placeholder closures are. Keep state in `Arc` and atomics or a lock, not in `&mut self`.
- **Case of the namespace in the call**: `placeholder_value` also lower-cases the namespace
  (`api/services.rs:222-227`).
- **Null player**: `player` is `None` when resolving without a player (for example console
  text). Providers must handle it.

### 9.3 Economy (`services.rs:421-490`)

- `Economy::available() -> bool` (`:425`), `Economy::name() -> Result<String>` (`:430`),
  `fractional_digits() -> Result<i32>` (`:435`), `currency_name(currency: &str, plural: bool) -> Result<String>` (`:440`),
  `format(currency: &str, amount: f64) -> Result<String>` (`:450`),
  `has_account(account: Uuid) -> Result<bool>` (`:455`), `create_account(account: Uuid) -> Result<()>` (`:460`),
  `balance(account: Uuid, currency: &str) -> Result<f64>` (`:465`),
  `deposit`, `withdraw(account, currency, amount: f64) -> Result<Outcome>` (`:470`, `:475`),
  `transfer(from, to, currency, amount) -> Result<Outcome>` (`:480`).
- ABI: `economy_balance` `[host]` (`crates/soulshale-abi/src/services.rs:340`), so the thread
  rule is UNVERIFIED; the SDK doc says every provider call "may be called from any thread"
  (`services.rs:177-179`), but it does not say consumer calls are thread-free.
- Errors: `NotFound` when no economy provider is present (`services.rs:1-2` in the doc block).

### 9.4 Groups (`services.rs:500-740`)

- `Holder::Player(Uuid) | Holder::Group(&str)` (`services.rs:524-530`).
- `GroupValue::{PrimaryGroup, Prefix, Suffix, Meta(&str)}` (`services.rs:500-520`).
- `Groups::of(player: Uuid, world: &str) -> Result<Vec<String>>` (`services.rs:685`), primary first;
  `Groups::all() -> Result<Vec<String>>` (`:695`); `Groups::value(holder, world, value) -> Result<Option<String>>` (`:705`);
  `Groups::primary(player)` (`:717`), `prefix(player)` (`:722`), `suffix(player)` (`:727`), `meta(player, key)` (`:732`).
- `on_groups_changed(f: impl Fn(Holder<'_>) + Send + Sync + 'static) -> Result<()>` (`:649`), on the thread that reports the change.
- ABI: `groups_list` `[host]` (`crates/soulshale-abi/src/services.rs:356`), `groups_value` `[host]` (`:358`), `groups_listen` `[host]` (`:360`).
- Groups tell the server a player's `prefix`/`suffix` (`group_value` `PREFIX`/`SUFFIX` at
  `crates/soulshale-abi/src/services.rs` consts). A placeholder should not hide these.

### 9.5 Protection (`services.rs:741-860`)

- `may(player: Option<Uuid>, action: Action, world: World, pos: BlockPos) -> Result<bool>` (`services.rs:842`). Not needed for placeholders.

### 9.6 Listing providers (`/papi list`)

- `services::providers(of: Contract) -> Result<Vec<ProviderInfo>>` (`services.rs:886-910`), with
  `ProviderInfo { plugin: String, priority: ServicePriority, name: String }` (`services.rs:863-870`)
  and `Contract::{Placeholders, Economy, Groups, Protection}` (`services.rs:874-882`).
- ABI: `providers(plugin, contract) -> Each<ServiceProvider>` `[host]` (`crates/soulshale-abi/src/services.rs:374`);
  `name` is the namespace of a placeholder provider, `plugin` the plugin id (`services.rs` struct `ServiceProvider`).
- Use this for `/papi list`. It returns the namespaces and the provider plugin for each.

### 9.7 Other plugins' C tables (Rust API without crate dependency)

- `provide_service(name: &str, version: u32, table: &'static impl Sync) -> Result<()>` (`crates/soulshale-plugin/src/data.rs:131`).
- `unsafe find_service::<T>(name: &str) -> Result<Option<(&'static T, u32)>>` (`data.rs:155`),
  `T` must be the `repr(C)` table the provider documents for that version.
- `withdraw_service(name: &str) -> Result<()>` (`data.rs:138`).
- Doc: `docs/plugins-providers.md:226-241`. Depend on the order with `depends`/`soft-depends` in `plugin.toml` (`docs/plugins.md:103-115`).
- ABI `lifecycle::provide_service` `[host]` (`crates/soulshale-abi/src/lifecycle.rs:43`), `find_service` `[host]` (`:47`).
- Recommended for a shared Rust API: a `repr(C)` table of plain function pointers, or simpler,
  keep the placeholder contract as the public API (other plugins call `resolve_placeholders`),
  and only add `provide_service` for non-text calls.

## 10. Other SDK facts relevant to the plugin

- Text values of the placeholder output are plain `String`. Provide `Text::mini` or `Text::plain`
  at the call site.
- `Player::online()` and `OfflinePlayer::all()` allocate a `Vec` and, for `known`, read the
  players folder (`players.rs:612` doc). Do not call them per placeholder.
- `OfflinePlayer::name()` (`offline.rs:117-127`) calls `all()` when the player is offline: a folder
  scan per call. Cache names.
- `OfflinePlayer::play_times()` (`offline.rs:130`) reads the saved data file on the calling
  thread (`players.rs:535-537`). Cache it, and use it off the tick.
- `profile`/`lookup` (`offline.rs:97-106`, `players.rs:659-666`) may wait for the network. Never in a
  placeholder.
- `Player::info`, `position`, `client`, `play_times`, `server::stats`, `World::time`, `World::weather`,
  `World::info`, `scoreboard`, `bossbar` writes, `items` are all `[global]`: good for placeholders.

## 11. Corrections to earlier findings

- **World name from a `WorldHandle` IS available.** The earlier finding ("no safe way") was
  wrong. `World::info(|i| ...)` (`crates/soulshale-plugin/src/world.rs:83`) runs `worlds::info`
  `[global]` (`crates/soulshale-abi/src/worlds.rs:549`), and `WorldInfo` has `dimension`
  (`minecraft:overworld`, `worlds.rs:297-298`) and `folder` (`worlds.rs:299-300`, "the default
  world's `level-name` for its dimensions"). The reverse lookup is `World::find(name)`
  (`world.rs:48`, `worlds.rs:551`). `PlayerInfo.world` and `PlayerPosition.world` give the handle
  of a player's world (`players.rs:239`, `:370`), both `[global]`.
- **Statistics are not global.** `PlayerMut::statistic` needs a `Ctx` (`player.rs:300`, ABI
  `players.rs:471` `[read(player)]`), so no playtime statistic from a placeholder unless it is
  cached by a task on the player's owner.
- **Health, food, XP, flying, sneaking, sprinting are not global** (section 1).
- **Difficulty is not global** (`worlds.rs:683` `[read]`).

## 12. Design consequences for the placeholder plugin

1. Use a **snapshot cache** (`Arc<RwLock<Snapshot>>` or an `ArcSwap`-like pattern, plus atomics).
   A `scheduler::every(Owner::Global, ...)` task updates the global-readable values (players'
   ping, game mode, op level, world, position, TPS/MSPT/tick, online count, weather, time).
   For `[read]` values (health, food, XP, flying, sneaking, sprinting, selected slot, difficulty),
   run a per-owner task (for example per player) or fill the cache from events
   (`PlayerToggleSneak`, `PlayerToggleSprint`, `PlayerToggleFlight`, `PlayerItemHeld`,
   `PlayerFoodLevelChange`, `PlayerExpChange`, `PlayerLevelChange`, `PlayerGameModeChange`,
   `PlayerChangeWorld`, `DIFFICULTY_CHANGE`). The event list is in section 8.
2. Placeholder closures read only the cache: no owner, no `Ctx`, no disk.
3. Register the namespaces you need, but note section 9.2: one provider answers per namespace, with
   no fallthrough. A simple design registers one namespace (for example `soulshale`, giving
   `%soulshale_ping%`) and dispatches the params itself. A second plugin that registers the same
   namespace takes over only by priority (`ServicePriority`).
4. `papi`-style command: `Command::literal("papi")` with `ArgType::GreedyString` for `parse`, and
   `services::providers(Contract::Placeholders)` for `list`.
5. Optional dependency: the plugin needs no `depends` entry. Consumers call
   `services::providers`/`resolve_placeholders` and get `NotFound` when no provider exists.
   Other plugins should use `soft-depends` in `plugin.toml` if they need load order.
6. MiniMessage: escape values before `Text::mini` (`\<`), or keep placeholder output as `Text::plain`.
7. Re-entrancy: guard the placeholder resolver with a depth counter (section 9.2).

## 13. UNVERIFIED list

- Consumer calls of `[host]` functions (`placeholder_resolve`, `placeholder_value`, `economy_*`,
  `groups_*`, `providers`, `has_permission`, `config_*`, `data_dir`, `protocol_version`, `find_service`) from
  any thread: the ABI does not say. The host implementation uses locks (`services.rs`, `api/data.rs:63-68`),
  but that was not traced for every call.
- `Player::has_permission` thread rule (`commands.rs:367` is `[host]`).
- Whether a held-item getter exists for non-Ctx reads: none found in `crates/soulshale-abi`.
- A server version name getter and a `server.properties` motd getter: none found.
- A process memory getter: none found in the SDK or ABI.
- Whether `Owner::Global` tasks run every tick.
- Whether `lockcheck::assert_free` fires in release builds (code reading: debug only).
- The recursion behaviour of nested placeholder resolution in a running server (code reading only).
- Whether the MiniMessage parser has an escape helper beyond `\<` (not found in `text/mini.rs`).
- Whether `PlayerView` and `Board`/`Objective` writes are safe from any thread (ABI `[global]`, but the SDK view wrappers were read, not run).
- Whether a `Board` shown to a player sends a sidebar update per score change (cost not measured).
