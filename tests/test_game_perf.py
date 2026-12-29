"""Offline checks for profiler logs, including saves without a following tick."""
import contextlib
import io
import unittest
import game_perf


class ProfilerLog(unittest.TestCase):
    save = ("[big-beagle] save_stages version=4 replay=0 truncated=0 budget=4000 speed_milli=1000 "
            "paused=0 records=3008 dirty=900 dirty_bytes=1000 raw=3000 wire=4000 pack_ins=750 encode_ins=1000 "
            "encode_us=3000 hash_us=500 base64_us=2000 dictionary_us=980 tail_us=20 total_us=6500")

    def test_stage_breakdown_and_tni_context(self):
        text = self.render("creating save Tower/Autosave Day 20 - 1517", self.save,
                           "[save] 4888 nodes over 25 polls | batch 394.5 ms / wall 682.9 ms",
                           "[save]   export 271.5 ms | json 46.5 ms", "creating save Tower/Manual", self.save)
        for expected in ("BB autosave", "BB manual", "900/3008 repacked", "75.0%", "dictionary 0.98",
                         "total 6.50 ms", "median 6.00 ms", "TNI autosave export 271.5 ms"):
            self.assertIn(expected, text)

    def test_native_check_excluded_and_fallback_separate(self):
        probe = "save_base64 native=1 native_us=500 checked=1 check_us=1500"
        text = self.render(probe, self.save, probe.replace("checked=1", "checked=0"), self.save,
                           "save_base64 native=0 native_us=0 checked=0 check_us=0", self.save)
        self.assertIn("first-save check 1.50 ms", text)
        self.assertIn("v4 Godot 4000/s", text)
        self.assertIn("v4 fallback 4000/s", text)
        self.assertEqual(text.count("n=1 excluding fingerprint"), 2)

    def test_stage_passthrough_and_incomplete(self):
        text = self.render(self.save.replace("replay=0", "replay=1"),
                           self.save.replace("truncated=0", "truncated=1"),
                           self.save.replace("total_us=6500", "total_us=400"), "save_stages version=4")
        self.assertIn("unknown v4 replay", text)
        self.assertIn("truncated", text)
        self.assertEqual(text.count("Incomplete or inconsistent"), 2)
        self.assertNotIn("median", text)

    def render(self, *lines):
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream):
            game_perf.report(lines)
        return stream.getvalue()

    def test_bridge(self):
        lines = ["passive us=1", "Bridge starting"]
        for speed in (125, 1000, 6000):
            for i, fast in enumerate((0, 1, 1, 0)):
                lines.extend([
                    f"ecalls phase={i} fast={fast} compare=1 godot=60 native=20 property=10 "
                    "method=12 array_at=8 array_len=3 dictionary=0",
                    f"perf phase={i} us=1000000 frames=10 callbacks=10 sum_us=200 p95=30 open=0",
                    f"stages phase={i} speed_milli={speed} setup_us=50 worker_us=100",
                    "measured budget=4000 reads=30 network=5 details=1 eligible=0",
                ])
        with self.assertRaises(ValueError):
            self.render(*lines)
        lines.append("Bridge complete")
        text = self.render(*lines)
        self.assertEqual(text.count("6× fast"), 1)
        self.assertIn("15.0 20.0 30–30 6.00 2.00", text)
        refs = [line.replace("Bridge", "Refs").replace("fast=", "fast=1 cached=") for line in lines]
        for i, line in enumerate(refs):
            if "ecalls phase=" in line:
                refs[i] += (" ctrl_hits=10 ctrl_misses=1 ctrl_invalid=0"
                            " timer_hits=3 timer_misses=2 timer_invalid=1")
        self.assertIn("20/2/0 6/4/2", self.render(*refs))
        refs[2] = refs[2].replace("fast=1", "fast=0")
        with self.assertRaises(ValueError):
            self.render(*refs)
        lines[-2] = lines[-2].replace("4000", "1500")
        with self.assertRaises(ValueError):
            self.render(*lines)

    def test_signals(self):
        lines = []
        for experiment, name in enumerate(("Lifetime", "Timeout"), 1):
            lines.append(name + " starting")
            for speed in (125, 1000, 6000):
                for i, mode in enumerate((0, experiment, experiment, 0)):
                    lines.extend([
                        f"watch phase={i} experiment={experiment} mode={mode} hits=1 refresh=2 "
                        "errors=0 exits=0 events=0 merged=0 taken=0 stale=0",
                        f"ecalls phase={i} fast=1 cached=0 compare=1 godot=60 native=20",
                        f"perf phase={i} us=1000000 frames=10 callbacks=10 sum_us=200 p95=30 open=0",
                        f"stages phase={i} speed_milli={speed} setup_us=50 worker_us=100",
                        "measured budget=4000 reads=30 network=5 details=1 eligible=0",
                    ])
            lines.append(name + " complete")
        text = self.render(*lines)
        self.assertEqual(text.count("Lifetime"), 6)
        self.assertIn("Timeout 6× on", text)
        with self.assertRaises(ValueError):
            self.render(*lines[:-1])
        lines[6] = lines[6].replace("mode=1", "mode=2")
        with self.assertRaises(ValueError):
            self.render(*lines)

    def test_headroom_uses_absolute_counter(self):
        text = self.render(
            "sandbox_budget units=2 timeouts=4",
            "save_budget_begin units=2 timeouts=4",
            "save_budget completed=1 units=2 timeouts_before=4 timeouts_after=4 us=3000 "
            "bytes=200 start=1000 end=524288 hash_start=2000 hash_end=3000",
        )
        self.assertIn("25.00%", text)
        self.assertIn("1,572,864 instructions remaining", text)
        self.assertIn("export=523,288 incl. fingerprint=1,000", text)

    def test_incomplete(self):
        self.assertIn("without a completion", self.render("save_budget_begin units=2 timeouts=0"))
        text = self.render("save_budget completed=0 units=2 timeouts_before=1 timeouts_after=2")
        self.assertIn("interrupted, timeout counter change=1", text)

    def test_no_counter_or_cap(self):
        prefix = "save_budget completed=1 timeouts_before=0 timeouts_after=0 us=1 bytes=1 start=0 hash_start=0 hash_end=0 "
        self.assertIn("unavailable", self.render(prefix + "units=1 end=0"))
        self.assertIn("No positive", self.render(prefix + "units=-1 end=100"))
        self.assertIn("cannot establish", self.render(prefix + "units=1 end=2000000"))


if __name__ == "__main__":
    unittest.main()