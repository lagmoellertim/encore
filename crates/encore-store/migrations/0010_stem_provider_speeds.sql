-- Migration 0010: speed measured for every run on option the computer can use with a model.
-- JSON object mapping provider name (cpu, webgpu, coreml) to x real time. `speed` and `tested_on`
-- keep holding the fastest option.

ALTER TABLE stem_models ADD COLUMN provider_speeds TEXT;
