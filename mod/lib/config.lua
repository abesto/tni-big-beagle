-- Durations below count five-minute simulation slots.
return {
    readBudgets={500,1000,1500,2500,4000}, defaultBudget=3,
    W=48, KEEP=288, SOFT=220, MAX_ROWS=36,
    BW="Bandwidth %",
    horizons={{"1h",12},{"3h",36},{"12h",144},{"1d",288},{"1w",2016}},
    maxSeries=96, maxPrograms=12, maxPorts=16, maxTags=12,
    scanBatch=6, sweepBatch=6, jobsPerTick=3,
    saveSlots=48, saveBytes=262144, saveTargets=256, saveSeries=8,
}
