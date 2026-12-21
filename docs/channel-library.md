# Channel Library

[Full directory and configuration keys](channel-index.md) · [Archive viewer guide](observatories.md) · [Main controls](../README.md#unified-wasd-controls--two-stage-focus)

## Try Shipping

1. Start Cybercenter with `--demo`. Press `/`, type `ship` and press Enter. The new wall contains **Ocean Cargo Radar** and **Harbor Basin**.
2. With Cargo highlighted, press Enter to engage it. Press `V` to change the vessel class, then Esc to return to the wall.
3. Press `/`, type `logistics shipping` and press Enter. The breadcrumb now starts with **Logistics**. Cargo keeps your filter. The directory also links to the other parent under **Also in**.
4. Press `*` to favorite the selected instrument. Use `H` to return Home, or Backspace to retrace your visits.

The two paths lead to the same collection. Every built-in channel has one standard instance, even if it appears in several collections. Views, filters and selections stay with that instance during a session. Favorites, Home slots and saved settings persist across launches.

## Browse without switching walls

Use the left directory on a wide Control Desk. Move left from the first pane to focus it, or click a row. Press `\` to hide or show the directory. On smaller terminals and in the other layouts, `\` opens a drawer.

| In the directory | What happens |
| --- | --- |
| Up / Down, `W` / `S` or wheel | Browse entries while the current wall keeps its active feeds. |
| Enter or `E` on a topic | See its collections. Right also expands a topic or Saved desks. |
| Overview | Open one distinct, enabled channel per collection when available. A disabled lead falls back to the next member. |
| All in topic | Page through every enabled channel in this topic once. |
| A collection | Rebuild the wall around the collection. The lead gets the large pane when space allows. |
| A channel on a collection wall | Bring it to the first pane in Control Desk. |
| Left or `A` | Go up one directory level. |
| Esc | Leave the directory with the current wall intact. |
| Home, Favorites, All channels, Saved desks | Open Home, your starred channels, the alphabetical wall, or a personal desk. |

The numbers `1`–`6` refer to panes on screen. `Tab` and `Shift+Tab` step through the current wall. `PgUp` and `PgDn` change pages. The number of panes depends on the terminal and layout. A small terminal may display two of the six Home channels at a time.

## Search and favorites

[![The Explore tab lists topics, collections and a channel preview](shot-explore.png)](shot-explore.png)

Press `/` and start typing. Left and Right switch tabs while keeping the query. Up and Down select a result. Enter opens it, and Esc cancels. You can also click a result to preview and double-click to open.

- **Explore** lists collections under each parent. Typing searches across topics, collections, channel names, custom titles on Home, configuration keys, descriptions and aliases. A shared collection appears once in the results. Add a parent name to choose the path.
- **Channels A–Z** lists individual instruments. Opening one focuses it in a related collection.
- **Favorites** follows the order in which you starred channels. Press `*` again to remove one. You can also open Favorites as a wall from the directory.

Previewing uses existing data or a labeled sample. It does not start a live subscription for a result. Channels marked **OFF** stay searchable. Open one to go to Channels, press Space to enable it, then `Ctrl+S` to save.

## Personalize the wall

**Home** starts with Global Tracking, System Telemetry, Weather Radar, Solar Activity, Market Tape and Audio Analyzer. Press `R` on a pane and search for a replacement. Selecting an instrument already on Home swaps the two positions. Shift+Arrow moves a channel. Use Configurations → Home slots to add or remove positions. Home holds one to six distinct channels.

You can keep **99 saved desks** alongside Home. Each has independent widget IDs, settings and a layout. From a generated wall such as Shipping, press `R` and enter a name. `Ctrl+U` clears the suggested name. Enter saves all enabled channels from the wall, including other pages, and opens the slot picker on your copy. Esc at that point keeps the copy unchanged. Esc at the name prompt cancels the save. Saved desks can repeat an instrument with different settings, up to 128 slots.

Press `G` to edit the selected instrument. In settings, `/` starts a channel search. Press Enter to keep the filter, Space to toggle availability globally, or `G` to inspect a matching instance on the current desk. `Ctrl+S` saves. The command palette (`Ctrl+K` or `~`) also offers Configurations via Tab.

`V` on the wall changes its layout. Layout choices for Home and saved desks persist. Generated collections keep their layout for the visit. With desk rotation enabled, only Home and saved desks rotate. Browsing the directory or a generated wall suspends rotation. Use `[` / `]` or `F1`–`F12` to switch directly.

## Configuration and upgrades

The first normal launch with an installed unversioned, version 1 or version 2 config validates a new version 3 setup, saves the original bytes to `config.toml.bak`, then atomically replaces the old file. If a backup exists, the next name is `config.toml.bak.1`, then `.2` and so on. A failed backup stops the upgrade. Unsupported versions are rejected.

The reset replaces **all old dashboards**, their per-widget settings and channel enablement. Global preferences such as the theme, display, rotation, top bar, cities, ticker symbols and refresh defaults carry over. The separate credentials file stays untouched. Use `--config /path/to/config.toml.bak` to open an old preset explicitly. As with any explicit preset, subsequent edits save to the selected file, so use a working copy if you want to retain the original backup.

For a fresh configuration, `dashboards = []` creates Home. The standard desk stores the full catalog in `widgets` and its visible references in `home`. Global `favorites` and `disabled_channels` use the [stable keys](channel-index.md#channels-a-z). For example, in [config.example.toml](../config.example.toml), change the top-level values before any table headers.

```toml
favorites = ["ocean_cargo", "harbor_clockwork", "flights"]
disabled_channels = ["matrix"]
```

A preset passed via `--config` keeps its original desks. If it has no Home, opening a library wall adds Home in memory. Browsing alone leaves the file unchanged. The next saved change writes the current version of the preset.

## Adding a channel

The directory is defined in [src/catalog.rs](../src/catalog.rs). The app derives topic contents, breadcrumbs, overviews, aliases, search results, available channels and the index from that registry.

The [R&D review](rd-review.md) shows how a batch of 44 prototypes was checked for overlap, data quality and usefulness. It includes examples of when to share a collection, add a measurement to an existing viewer or give a channel its own controls.

1. **Choose a placement.** Reuse a collection if the new channel answers the same question. Put a channel in several collections by listing their identifiers in its `channels!` entry. To share a whole collection, add a second parent to `collections!`, as Shipping does with `[Ocean, Logistics]`. No extra widget or provider registration is needed for another path.
2. **Register the instrument once.** Choose a unique, permanent configuration key. Add its display title, compact title, collection list, source capability, minimum usable size, search aliases and short description. Put the preferred collection first. Keep existing keys stable when moving or renaming items.
3. **Connect its behavior.** Implement the renderer and any required source mapping, controller and keyboard hints. Declare the size needed for full annotations. Keep the plot or character effect visible in a [small grid tile](grid-graphics.md) and show missing data explicitly. Test the actual provider and controls separately from catalog membership.
4. **Keep groups readable.** The current checks expect two to six collections per topic and two to six instruments per collection. Split a crowded group by use case. Give every collection a member as its lead. Overviews skip repeats.
5. **Verify and document.** Add a search or routing test for new aliases and alternate paths. Test the small and wide layouts. Run `cargo run --quiet --example catalog -- --write` to refresh the index, then `./scripts/check.sh`. Review visual fixture changes when the catalog counts or order change.

Existing Home configurations acquire missing catalog entries on load. Previously saved widget settings, Home choices and personal desk membership remain intact.

### Adding an offline archive viewer

[Panama Canal Replay](../src/observatories/gatun_replay.rs) is a working example. One row in [the catalog](../src/catalog.rs) gives it a controller, renderer, controls, click targets and an entry under both parents of **Ports & canals**.

```rust
GatunReplay(gatun_replay) => "gatun_replay", "PANAMA CANAL REPLAY", "GATUN",
    [Ports], Archive, graphic(92, 26), "gatun lake elevation panama canal water transits shipping ship beam drought locks traffic",
    "Panama Canal Authority daily Gatun levels and completed monthly transits by beam, Jan-Aug 2024";
```

In this entry, `GatunReplay` is the Rust variant, `gatun_replay` in parentheses names the module, and the quoted key persists in settings. Keep the key even if you change the title or move the instrument. To share a viewer across unrelated collections, use a list such as `[WaterIce, Tides]`. To share an entire collection, give it multiple parent topics. Neither operation creates a second widget.

1. **Record the source.** In `src/providers/fixtures/<name>/` include a short README, source terms, a reproducible export and the smallest useful data slice. Preserve missing values, units and timestamps. Credit the original data and any transformations in [NOTICE](../NOTICE).
2. **Pack the data.** List raw inputs in `OBSERVATIONS` in [build.rs](../build.rs), relative to the fixture root. The output retains the directory name so two providers can both ship `stations.csv`. Use `archive_text!`, `archive_labels!` or `archive_bytes!` to load them once on demand. Include already compressed `.z` files directly.
3. **Implement the module.** The [dispatcher](../src/observatories/mod.rs) uses the module’s `BANDS`, `KEYS`, `SOURCES`, `Ctrl`, `render` and `pick`. Implement `Ctrl::action`, `Ctrl::set` and `Ctrl::is_3d`. Store only selection and playback state in `Ctrl`. Use `Ctrl::read` to retrieve it from the scene. Keep decoded records in the module’s shared archive. The catalog generates `Ctrl::KIND` and the unique drawing tag `Ctrl::TAG`.
4. **Make the small view useful.** Use [the presentation helpers](../src/observatories/display.rs) to keep a readable value above the plot. Set `BANDS` to the rows reserved for annotations in the full view. Below the catalog graphics size, `Ctrl::canvas` fits the same projection and a short summary into the grid tile. Use that rectangle and the same camera for drawing and selection. The hit test receives the normalized cell center. Give the frame cache the resolved selection and camera pose. Check native images, Unicode, ASCII and reduced color at 80 columns.
5. **Test the viewer.** Add cases for a known source record, gaps, alternate modes and picking after rotation. Add a one-widget example and link it in [the archive guide](observatories.md). Shared tests exercise catalog dispatch, terminal sizes, themes and both graphics paths. New archives automatically receive a benchmark case when one does not already exist.

```sh
rustfmt --edition 2024 src/observatories/*.rs
cargo fmt --all
cargo test --lib observatories::
cargo run --quiet --example catalog -- --write
./scripts/check.sh
BENCH_FILTER=archive-gatun_replay cargo run --release --example bench
BENCH_DRAG=1 BENCH_FILTER=archive-gatun_replay cargo run --release --example bench
```

For an intentional change to the directory or footer, run `UPDATE_SCREEN_FIXTURES=1 cargo test --test screens deterministic_screen_fixtures` and inspect the changes in `tests/fixtures` before accepting them.
