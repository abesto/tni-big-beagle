# Big Beagle

🧑‍🎨 This mod is fully vibe-coded under expert supervision. I've been using it happily, but consider it *very* experimental.

A network and program monitor for **Tower Networking Inc.** Press **F7** or open Big Beagle on the primary MobileOS computer to find saturated links, spot programs hitting their output limits, and see what happened while you were working on another floor.

**[Download the latest release](https://github.com/abesto/tni-big-beagle/releases/latest)** · [Changelog](https://github.com/abesto/tni-big-beagle/blob/main/CHANGELOG.md) · [Report an issue](https://github.com/abesto/tni-big-beagle/issues)

| Network · 141 devices and links | Server · 48 hours on @a0ydns |
| --- | --- |
| ![Fleet showing current traffic, peak usage and how often each target hit capacity](docs/screenshots/fleet.png) | ![Server traversals above utilization charts for dns-server, padu_v1 and dns-lite](docs/screenshots/device.png) |

<details>
<summary>More screenshots · programs, routers, switches, firewalls and links</summary>

| Programs by host | Router |
| --- | --- |
| ![DNS servers ranked by how often they hit their output limit over 12 hours](docs/screenshots/programs.png) | ![Disco Micro router showing received and sent traffic on port 5](docs/screenshots/routers.png) |
| **Switch** | **Firewall** |
| ![Blade5 switch showing a peak of 26 traversals against a nominal 25 and traffic on port 2](docs/screenshots/switch.png) | ![FireWatch ES4A with traversal history and packet inspection reserves](docs/screenshots/firewall.png) |

**Link from F034 to F032**

![Cat5e copper link with a daily cost of 124 and a peak of 49 traversals against a nominal 45](docs/screenshots/link.png)

</details>

## Install

Big Beagle **0.3.2** targets **Tower Networking Inc. 0.14.4**. The ZIP includes everything you need to run the mod.

1. Close TNI. Download **`big-beagle-0.3.2.zip`** from the [release assets](https://github.com/abesto/tni-big-beagle/releases/tag/v0.3.2). The automatic source archives omit the executable.
2. Extract the ZIP into `%APPDATA%\Godot\app_userdata\Tower Networking Inc\mods` on Windows. Check that `entry.elf` and `mod.jsonc` sit directly inside `mods\big-beagle`.
3. Start TNI and enable **Big Beagle 0.3.2** in your Mod Manager preset. Load a tower and press **F7** or click **Big Beagle** on the primary MobileOS desktop.

Click **Close application** to return to the MobileOS desktop. Big Beagle keeps monitoring in the background. It works on disconnected devices and needs no collector server, network bandwidth or Rocket Store purchase.

## Find a bottleneck

**Network** has filters for routers, switches, firewalls, links and servers. Choose **All** to include every device and link.

To find a busy link, select **Links** and sort by **Full**. A link at 30% right now may have hit capacity repeatedly over the last hour. Change **Range** to compare 1 hour, 3 hours, 12 hours, 1 day, 1 week or 2 weeks of game time. The order stays stable as readings change. Click **Refresh** to sort again.

| Column | What it measures |
| --- | --- |
| Used/max | Traversals used in a tick and installed capacity |
| Net | Used traversals as a percentage of capacity |
| Util | Program output as a percentage of its rated output |
| Peak | Highest observed utilization in the selected range |
| Full | Five-minute slots that reached 100% at least once, divided by observed slots |

For example, **Full 3/12** means three of twelve observed slots hit capacity. A single spike is enough to mark a slot. Full gets warmer as the share increases, from teal to red for network traffic and blue to pink for program output. Hover over a count for the percentage. An asterisk indicates partial coverage. Hover over the peak to check how much data was available.

After you resize a link, **Full** counts only observations at the new size within the selected range. It skips a five-minute slot if Big Beagle saw both sizes during that slot. **Peak** still covers the entire range.

## Read a device dashboard

Open a device to see its floor and warranty days left. Hardware faults appear alongside these values. Hover over the summary for hardware status, registration day and hardware address. **Copy** adds the device to the in-game clipboard, where you can choose its network or hardware address. Links show their medium, grade when available, and daily cost.

The first chart shows **Traversals / tick** against installed capacity. Hover over its title for the percentage, or choose **Bandwidth %** in **Metrics** to chart it instead. **Nominal** is the current rated maximum where known. Each chart scales to the higher of that value and the observed peak. A red line marks the nominal value. Pinned comparisons use the larger scale across both devices.

Use the **Auto** button beside **Pin** to cycle through **Auto**, **Bars**, **Lines** and **Steps**. The choice applies to all charts in this save. Auto draws bars for a single series and steps for multiple series. Steps hold each interval’s peak until the next boundary.

Each port has one chart with received traffic in teal and sent traffic in amber. Both directions share a scale. The chart divides each counter increase by the number of in-game minutes between readings. For example, 120 received over 10 minutes appears as 12/min. A long interval smooths short bursts. Earlier gaps stay empty. A counter reset starts a new baseline. Raw **/ sample** readings from older saves remain under **Metrics** until they expire or the device reaches its 96-metric limit and needs room for new readings.

## Find a busy program

Switch to **Programs** to see producers grouped by host. **Flat list** ranks individual programs across hosts. When the game reports program load, the **Load** column shows it in game units. Otherwise **Out/tick** shows sampled production and nominal capacity. **Util**, **Peak** and **Full** always refer to output utilization on this tab.

Click a server name to see its largest programs first, ranked by the sum of CPU, GPU, stack size and install size. Click a program row to put that program first. Its chart shows load when available, otherwise output utilization for programs with a fixed rate or raw output for the rest.

In the [Programs screenshot](docs/screenshots/programs.png), both `@a1xdns` and `@a0xdns` peaked at 100%. The **Full** column shows why `@a1xdns` ranks higher. Its DNS server hit capacity in 9 of 89 observed slots, compared with 3 of 91 on `@a0xdns`.

Open **Programs** and choose **Hide...** (or **Hidden** if you already hid a program) and click a program name to hide it on every host. Click **Done** to return. Hidden programs no longer affect host rankings or the flat list. Sampling and device charts stay unchanged. To bring a program back, open **Hidden** and click its name again. Each save remembers its own choices.

## Compare two devices

Open a router and click **Pin**, then return to the fleet and select a link. When both have the same metric, Big Beagle overlays the pinned readings in lilac on the first chart. For ports, pinned RX is lilac and pinned TX is pink. Bars sit side by side. **Metrics** lets you search for ports, programs and other counters. Labels below each chart show the in-game day and time at the start, midpoint and latest minute. Hover over a reading for its interval and value.

Charts cover 4, 8, 24 or 48 in-game hours. Each point shows the peak over 5, 10, 30 or 60 minutes respectively. A gap means no observation. In Lines mode, isolated readings appear as dots. A point on the baseline means zero. Chart averages and percentiles summarize five-minute peaks.

The vertical blue line marks the start of your current session. On link charts, the red capacity line steps up or down when Big Beagle detects a resize. Hover over the change to see the in-game time and new capacity.

## Sampling and saves

![Status panel showing a budget of 4,000 reads per second](docs/screenshots/budget.png)

**Scan** refreshes the inventory. **Status** shows the queue and estimated reads. **Pause sampling** stops collection until you resume it. The fleet marks stale readings with **old** and unavailable values with **--**.

**Budget** sets how many times per real second Big Beagle can read data from the game across the whole tower. The count is an estimate. Checking one device can take several reads. The options are 500, 1,000, 1,500, 2,500, 4,000 (default) and 6,000. Each save remembers its budget. If the game stutters, try 2,500 or 1,500. Faster game speeds leave fewer readings per in-game hour.

In **By slot** mode, network use and server programs take priority. Big Beagle rotates through background ports as the budget allows. Opening or pinning a device gives it more frequent checks. Large fleets can have gaps, especially at high speeds.

### What survives a reload?

Big Beagle saves dashboard settings and up to **48 in-game hours of five-minute chart peaks**, including port activity and program load. For **Peak** and **Full**, it keeps up to **14 in-game days** of network and program utilization. Gaps stay empty and only observed slots count toward Full.

Big Beagle matches devices by hardware address and model, and links by description. It skips ambiguous matches. History loads in batches. Check **Status** for **Restoring** after you load a save.

History is limited to 8 MiB, 256 targets and 96 metrics per target. If history reaches the byte limit, Big Beagle logs a warning and omits the remaining records.

## Build and test

On Ubuntu 24.04 or WSL, use stable Rust with rustup, Python 3.13 and the RISC-V cross compiler. Run these commands from the repository root.

```sh
sudo apt-get install build-essential g++-14-riscv64-linux-gnu git curl
rustup target add riscv64gc-unknown-linux-gnu
bash build.sh
python3 package.py
```

The first build fetches the Godot Sandbox SDK and TNI modding kit. Set `SDK` and `KIT` to use local checkouts. The output is `dist/big-beagle-0.3.2.zip`. See [SDK-LICENSE](SDK-LICENSE) for the bundled SDK license.

For the [regression suite](tests/REGRESSIONS.md), use a full Git clone with the 0.2.1 commit available. The suite extracts that release into `build/legacy` and generates saves using its Lua code. It checks migration, the dashboard, Base64 transport and both ZIPs. The profiler ZIP is for local diagnostics only.

```sh
python3.13 -m venv .venv
source .venv/bin/activate
python -m pip install --only-binary=:all: -r tests/requirements.txt
bash tests/check.sh
```

## Release

Update `mod/mod.jsonc` and the version references above. Move player-facing changes from Unreleased to a dated section in [CHANGELOG.md](CHANGELOG.md) and update its comparison links. Preview the notes with `python release_notes.py v0.3.2`. Check the MobileOS launcher, history import, save, reload and shutdown in TNI before tagging. Pushing a matching `vMAJOR.MINOR.PATCH` tag runs the suite and publishes only the release ZIP with those notes.

## License

Big Beagle's original code is available under the [Zero-Clause BSD license](LICENSE). This is an unofficial mod. Tower Networking Inc. and its game assets belong to their respective owners. Game screenshots are excluded from the code license.
