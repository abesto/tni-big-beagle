# Big Beagle

🧑‍🎨 This mod is fully vibe-coded under expert supervision. I've been using it happily, but consider it *very* experimental.

A network and program monitor for **Tower Networking Inc.** Open Big Beagle on the primary MobileOS computer to find saturated links, spot programs hitting their output limits, and see what happened while you were working on another floor.

**[Download the latest release](https://github.com/abesto/tni-big-beagle/releases/latest)** · [Changelog](https://github.com/abesto/tni-big-beagle/blob/main/CHANGELOG.md) · [Report an issue](https://github.com/abesto/tni-big-beagle/issues)

| Network · 107 devices and links | Server · four hours on @a0xdns |
| --- | --- |
| ![Fleet showing current traffic, peak usage and how often each target hit capacity](docs/screenshots/fleet.png) | ![Server traversals above utilization charts for dns-server, padu_v1 and dns-lite](docs/screenshots/device.png) |

<details>
<summary>More screenshots · programs, routers, switches, firewalls and links</summary>

| Programs by host | Router |
| --- | --- |
| ![29 programs on 11 hosts ranked by how often they hit their output limit](docs/screenshots/programs.png) | ![Disco Micro 2G showing received and sent traffic on three ports](docs/screenshots/routers.png) |
| **Switch** | **Firewall** |
| ![Blade5 switch showing traversal peaks at its limit of 25 and traffic on ports 0–2](docs/screenshots/switch.png) | ![FireWatch ES4A with traversal history and packet inspection reserves](docs/screenshots/firewall.png) |

**Link from F013 to F012**

![Cat5e copper link with a daily cost of 97 and a peak of 46 traversals against a nominal 45](docs/screenshots/link.png)

</details>

## Install

Big Beagle 0.2.1 targets Tower Networking Inc. 0.14.4 and [LuaJIT Support](https://github.com/treefarmer741/Tower-Networking-Inc-modding-kit) 0.2.1. Back up your save before trying this early release.

1. Close the game. Download `big-beagle-0.2.1.zip` from the release assets. GitHub's automatic source archives have a different folder layout.
2. Extract the ZIP into `%APPDATA%\Godot\app_userdata\Tower Networking Inc\mods` on Windows. The manifest should be at `mods\big-beagle\mod.jsonc`. When upgrading, replace the previous `big-beagle` folder.
3. Enable LuaJIT Support and Big Beagle in Mod Manager. If you used a development build, select the new version when updating the preset.
4. Load a save, open the primary MobileOS computer and scroll to **Big Beagle**.

Big Beagle keeps monitoring when you close the app. It works on disconnected devices and needs no collector server, network bandwidth or Rocket Store purchase.

## Find a bottleneck

**Network** has filters for routers, switches, firewalls, links and servers. Choose **All** to include every device and link.

To find a busy link, select **Links** and sort by **Full**. A link at 30% right now may have hit capacity repeatedly over the last hour. Change **Range** to compare 1 hour, 3 hours, 12 hours, 1 day or 1 week of game time. The order stays stable as readings change. Click **Refresh** to sort again.

| Column | What it measures |
| --- | --- |
| Used/max | Traversals used in a tick and installed capacity |
| Net | Used traversals as a percentage of capacity |
| Util | Program output as a percentage of its rated output |
| Peak | Highest observed utilization in the selected range |
| Full | Five-minute slots that reached 100% at least once, divided by observed slots |

For example, **Full 3/12** means three of twelve observed slots hit capacity. A single spike is enough to mark a slot. Full gets warmer as the share increases, from teal to red for network traffic and blue to pink for program output. Hover over a count for the percentage. An asterisk indicates partial coverage. Hover over the peak to check how much data was available.

## Read a device dashboard

Open a device to see its floor and warranty days left. Hardware faults appear alongside these values. Hover over the summary for hardware status, registration day and hardware address. **Copy** adds the device to the in-game clipboard, where you can choose its network or hardware address. Links show their medium, grade when available, and daily cost.

The first chart shows **Traversals / tick** against installed capacity. Hover over its title for the percentage, or choose **Bandwidth %** in **Metrics** to chart it instead. **Nominal** is the current rated maximum where known. Each chart scales to the higher of that value and the observed peak. A red line marks the nominal value. Pinned comparisons use the larger scale across both devices.

Use the **Auto** button beside **Pin** to cycle through **Auto**, **Bars**, **Lines** and **Steps**. The choice applies to all charts in this save. Auto draws bars for a single series and steps for multiple series. Steps hold each interval’s peak until the next boundary.

Each port has one chart with received traffic in teal and sent traffic in amber. Both directions share a scale. The chart divides each counter increase by the number of in-game minutes between readings. For example, 120 received over 10 minutes appears as 12/min. A long interval smooths short bursts. Earlier gaps stay empty. A counter reset starts a new baseline. Raw **/ sample** readings from older saves remain under **Metrics** until they expire or the device reaches its 96-metric limit and needs room for new readings.

## Find a busy program

Switch to **Programs** to see producers grouped by host. **Flat list** ranks individual programs across hosts. When the game reports program load, the **Load** column shows it in game units. Otherwise **Out/tick** shows sampled production and nominal capacity. **Util**, **Peak** and **Full** always refer to output utilization on this tab.

Click a server name to see its largest programs first, ranked by the sum of CPU, GPU, stack size and install size. Click a program row to put that program first. Its chart shows load when available, otherwise output utilization for programs with a fixed rate or raw output for the rest.

In the [Programs screenshot](docs/screenshots/programs.png), both DNS programs on `@a0ydns` peaked at 100%. **Full** tells you that `dns-lite` hit its limit in 76 of 233 observed slots, while `dns-server` did so in just 7.

Choose **Programs → Hide...** and click a program name to hide it on every host. Click **Done** to return. Hidden programs no longer affect host rankings or the flat list. Sampling and device charts stay unchanged. To bring a program back, open **Hidden** and click its name again. Each save remembers its own choices.

## Compare two devices

Open a router and click **Pin**, then return to the fleet and select a link. When both have the same metric, Big Beagle overlays the pinned readings in lilac on the first chart. For ports, pinned RX is lilac and pinned TX is pink. Bars sit side by side. **Metrics** lets you search for ports, programs and other counters. Labels below each chart show the in-game day and time at the start, midpoint and latest minute. Hover over a reading for its interval and value.

Charts cover 4, 8 or 24 in-game hours. Each point shows the peak over 5, 10 or 30 minutes respectively. A gap means no observation. In Lines mode, isolated readings appear as dots. A point on the baseline means zero. Chart averages and percentiles summarize five-minute peaks.

## Sampling and saves

![Status panel showing a budget of 1,000 reads per second](docs/screenshots/budget.png)

**Scan** refreshes the inventory. **Status** shows the queue and estimated reads. **Pause sampling** stops collection until you resume it. The fleet marks stale readings with **old** and unavailable values with **--**.

**Budget** cycles through 500, 1,000, 1,500 (default), 2,500 or 4,000 estimated reads per real second. Each save remembers its budget. Faster game speeds leave fewer readings per in-game hour.

In **By slot** mode, network use and server programs take priority. Big Beagle rotates through background ports as the budget allows. Opening or pinning a device gives it more frequent checks. Large fleets can have gaps, especially at high speeds.

### What survives a reload?

Big Beagle saves dashboard settings and up to **24 in-game hours of five-minute chart peaks**, including port activity and program load. For **Peak** and **Full**, it keeps up to **seven in-game days** of network and program utilization. Gaps stay empty and only observed slots count toward Full.

You can load a 0.1.0 save. Its existing readings carry over and the longer history fills as you play. Keep a backup if you plan to downgrade. Version 0.1.0 cannot read the new history format.

Big Beagle matches devices by hardware address and model, and links by description. It skips ambiguous matches. History loads in batches. Check **Status** for **Restoring** after you load a save.

To change retention, edit `lib/config.lua` in the installed mod before starting the game. Both settings count five-minute slots.

| Setting | Default | Range |
| --- | ---: | --- |
| `saveSlots` | 288 | 1–288 (24 hours) |
| `saveFleetSlots` | 2016 | 1–2016 (7 days) |

The default save limits are 8 MiB of history, 256 targets and 96 metrics per target. If the history reaches the byte limit, Big Beagle logs a warning and omits the remaining records. Reducing retention can discard older readings on your next save.

## Build and test

Use Python 3.13 from the repository root. Building requires only the standard library.

```sh
python build.py
```

The installable archive is written to `dist/big-beagle-0.2.1.zip`. The builder packages the Lua source and manifest from `mod/` with this README, its screenshots and the license.

For tests, install the pinned LuaJIT binding in a virtual environment and run the suite against the built ZIP.

```sh
python -m pip install --only-binary=:all: -r tests/requirements.txt
python tests/run.py
```

The tests run the packaged entry point against a mock Godot bridge. They cover dashboard interactions, disappearing devices, persistence and a 107-target workload. Run `python tests/profile.py` to measure Lua work and slot coverage for 107 targets. The mock assumes 60 callbacks per real second and 80, 40 and 20 callbacks per five-minute slot at 1×, 2× and 4×. Run `python tests/profile.py --history` to measure a week of dense and sparse readings across 107 targets, including the median of five exports. These timings exclude the game engine. Check the launcher, save reload and shutdown in the game before publishing.

## Release

Write player-facing changes under `## [Unreleased]` in [CHANGELOG.md](https://github.com/abesto/tni-big-beagle/blob/main/CHANGELOG.md). Use inline links in release notes. On release day, move the changes under a heading such as `## [0.2.1] - YYYY-MM-DD` with the actual date. Leave an empty Unreleased heading and update the comparison links at the bottom.

Update the version in `mod/mod.jsonc`, the startup message in `mod/lib/ui.lua` and the version examples above. Preview the exact release text with `python release_notes.py v0.2.1`. Commit and push the changes. Once tests pass, push a matching tag.

```sh
git tag v0.2.1
git push origin v0.2.1
```

The release workflow checks the tag against the manifest, rebuilds and tests the ZIP, then publishes it with the matching changelog entry. A missing, duplicate, undated or empty entry stops the release.

## License

Big Beagle's original code is available under the [Zero-Clause BSD license](LICENSE). This is an unofficial mod. Tower Networking Inc. and its game assets belong to their respective owners. Game screenshots are excluded from the code license.
