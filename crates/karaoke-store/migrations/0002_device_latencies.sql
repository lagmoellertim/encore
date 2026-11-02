-- Migration 0002: Device latencies table for per-hardware audio input latency calibration

CREATE TABLE IF NOT EXISTS device_latencies (
    device_id TEXT PRIMARY KEY,
    latency_ms INTEGER NOT NULL
);
