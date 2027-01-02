# Changelog

Big Beagle follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [Unreleased]

## [0.3.3] - 2027-01-02

### Changed

- The fleet dashboard skips unchanged cells and updates **Full** counts incrementally as the time window moves.
- Device charts reuse time labels and tooltips to reduce refresh work when the in-game minute changes.

## [0.3.2] - 2027-01-01

### Added

- The red line on link charts now steps up or down when capacity changes. Hover over a step to see when Big Beagle detected the resize and what the new capacity was.
- A vertical blue line on each chart marks when you started or loaded the game.

### Fixed

- Resizing a link starts a fresh **Full** count. If Big Beagle saw both sizes in one five-minute slot, it skips that slot. **Peak** still covers the selected range.

## [0.3.1] - 2026-12-30

### Fixed

- Clicking **Close application** while Big Beagle is open now returns you to the MobileOS desktop. Previously, the button said **Close MobileOS** and closed the entire display.

## [0.3.0] - 2026-12-29

Big Beagle 0.3.0 is a full rewrite. Rust handles sampling, history and charts, and C++ connects the mod to the game and its UI. You no longer need LuaJIT Support. The rewrite collects data **roughly four times as fast** as the Lua version in benchmarks.

### Upgrading from Lua

**0.2.1 was the last Lua release.** Big Beagle 0.3.0 imports your history and settings automatically. Older versions cannot read history saved by 0.3.0.

1. **Back up your tower before playing.** An autosave can write the new format before you save manually.
2. Close the game and move the old `big-beagle` folder outside `mods`. Both versions use the same mod ID. Extract `big-beagle-0.3.0.zip` into `mods`.
3. Select Big Beagle 0.3.0 in your Mod Manager preset. You can disable LuaJIT Support if no other mods need it.
4. Load your tower and check that a familiar device still shows its history.

To go back, reinstall the Lua version, enable LuaJIT Support and load the backup you made before upgrading.

### Added

- **F7** opens Big Beagle on the primary MobileOS computer.

### Changed

- More compact storage doubles the history Big Beagle can keep within the same save limit. Device charts go from 24 to **48 in-game hours**, and **Peak** and **Full** go from one to **two in-game weeks**.
- **Sampling budget** sets roughly how many values Big Beagle can read from the whole tower per real second. A lower budget can leave gaps in charts or miss short spikes. A higher budget uses more CPU time and can lower your FPS.

  The Rust and C++ rewrite makes sampling more efficient, so the default rose from 1,500 to **4,000 reads per second** and the maximum from 4,000 to **6,000**. Existing saves keep their selected budget.

  Start at **4,000**. If you see gaps in a large tower or at high game speed, try **6,000**. If you lose FPS, lower **Budget** under **Status** one step at a time.

## [0.2.1] - 2026-12-29

### Fixed

- Catch cleanup errors when the game recycles a device that Big Beagle recently sampled.
- Spread memory cleanup across game ticks to reduce the risk of autosave timeouts.
- Resume monitoring after an interrupted callback if the game can still run the mod. Repeated interruptions slow down retries.
- Scan less often when a save contains history for devices that are no longer in the tower. **Scan** still checks immediately.

## [0.2.0] - 2026-12-28

### Added

- Saves retain up to 24 in-game hours of charts and seven days of fleet utilization for **Peak** and **Full**.
- Charts show in-game time and a red line at nominal capacity. Choose bars, lines or steps, or let **Auto** choose. **Pin** overlays a second device on the same scale.
- **Firewalls** has its own fleet filter. **Programs → Hide...** hides a program across all hosts without stopping collection.
- Device headers show floor and warranty. **Copy** adds the device to the in-game clipboard. Link headers show cable type and daily cost.

### Changed

- Device dashboards start with traversal counts against installed capacity. Server programs follow in order of resource reservations, largest first.
- Port charts show RX and TX together as rates per in-game minute. Background sampling rotates through ports as the budget allows.
- Big Beagle imports v0.1.0 history. Keep a backup if you might downgrade because v0.1.0 cannot read the new format.

### Fixed

- Port charts stay in place as traffic changes. Opening a device after a long gap no longer turns accumulated traffic into a spike.
- Inventory appears while history loads. Devices that report their hardware address late can recover saved readings.

## [0.1.0] - 2026-12-28

### Added

- Monitor devices, links and programs from the primary MobileOS computer.
- Sort the fleet by utilization, peaks or saturation. Open a device for historical charts and pin it for comparison.
- Adjust the sampling budget and save up to four in-game hours of selected readings.

[Unreleased]: https://github.com/abesto/tni-big-beagle/compare/v0.3.3...HEAD
[0.3.3]: https://github.com/abesto/tni-big-beagle/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/abesto/tni-big-beagle/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/abesto/tni-big-beagle/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/abesto/tni-big-beagle/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/abesto/tni-big-beagle/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/abesto/tni-big-beagle/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/abesto/tni-big-beagle/releases/tag/v0.1.0
