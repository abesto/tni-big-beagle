-- Durations count five-minute slots.
return {
    readBudgets={500,1000,1500,2500,4000}, defaultBudget=3,
    chartStyles={"Auto","Bars","Lines","Steps"},
    W=48, KEEP=288, SOFT=220, MAX_ROWS=36,
    BW="Bandwidth %",
    horizons={{"1h",12},{"3h",36},{"12h",144},{"1d",288},{"1w",2016}},
    maxSeries=96, maxPrograms=12, maxPorts=16, maxTags=12,
    scanBatch=6, sweepBatch=6, jobsPerTick=3,
    -- Saved five-minute slots. Chart range 1..288, fleet range 1..2016.
    saveSlots=288, saveFleetSlots=2016,
    saveBytes=8388608, saveTargets=256, saveSeries=96,
}
