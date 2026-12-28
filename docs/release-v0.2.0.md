Big Beagle now remembers up to **24 in-game hours of charts** and **seven days of fleet history** across reloads. Set **Range** to **1w** and sort by **Full** to see which links or programs keep hitting capacity, even when they’re quiet right now.

### What’s new

- **Device dashboards** open with traversals per tick against installed capacity. The red line marks the nominal limit. Charts show in-game time and expand to fit peaks above that limit.
- **Port charts** put RX and TX on one scale. Both show traffic per in-game minute, so opening a device after a long gap no longer turns accumulated traffic into a spike. Big Beagle samples ports in the background as the budget allows.
- **Pinned comparisons** overlay both devices on one chart. Choose **Auto**, **Bars**, **Lines** or **Steps**. Auto uses bars for a single series and steps for comparisons.
- **Server dashboards** put the programs with the largest resource reservations first. In **Programs**, use **Hide...** to hide a program across all hosts. It still gets sampled and appears on device dashboards.
- **Firewalls** have their own fleet filter. Device headers show floor and warranty, and **Copy** adds the device to the in-game clipboard. Link headers show cable type and daily cost.

### Installing or upgrading

For **Tower Networking Inc. 0.14.4** with **LuaJIT Support 0.2.1**. Back up your save, close the game and extract `big-beagle-0.2.0.zip` into the game’s mods directory. Replace the old `big-beagle` folder if upgrading, then enable the new version in Mod Manager.

Big Beagle imports readings from v0.1.0 saves. The longer history fills as you play. **v0.1.0 can’t read history saved by v0.2.0**, so keep your backup if you might downgrade.

[Installation instructions and screenshots](https://github.com/abesto/tni-big-beagle/blob/v0.2.0/README.md) · [Full changelog](https://github.com/abesto/tni-big-beagle/compare/v0.1.0...v0.2.0)
