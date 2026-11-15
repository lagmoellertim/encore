-- Migration 0004: Add calibrated flag to device_latencies table
ALTER TABLE device_latencies ADD COLUMN calibrated INTEGER NOT NULL DEFAULT 0;
