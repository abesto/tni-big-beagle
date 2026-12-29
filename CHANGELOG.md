# Changelog

Big Beagle follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [Unreleased]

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

[Unreleased]: https://github.com/abesto/tni-big-beagle/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/abesto/tni-big-beagle/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/abesto/tni-big-beagle/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/abesto/tni-big-beagle/releases/tag/v0.1.0
