//! A ring buffer of recent readings, for the tile sparklines and the history
//! plots.
//!
//! Each series only grows when its own sensor reports a value, so a metric the
//! machine does not expose stays empty and its graph is simply not drawn.

use sensor_hub::Snapshot;

/// How many samples the history keeps, at one per second: one hour.
pub const CAPACITY: usize = 3600;

/// Recent values of every plottable metric, oldest first.
#[derive(Debug, Default)]
pub struct History {
    /// Package temperature, °C.
    pub cpu_temperature: Vec<f32>,
    /// Package power, W.
    pub cpu_power: Vec<f32>,
    /// CPU usage, %.
    pub cpu_load: Vec<f32>,
    /// GPU core temperature, °C.
    pub gpu_temperature: Vec<f32>,
    /// GPU usage, %.
    pub gpu_load: Vec<f32>,
    /// GPU board power, W.
    pub gpu_power: Vec<f32>,
    /// RAM in use, %.
    pub ram_used: Vec<f32>,
    /// VRAM in use, %.
    pub vram_used: Vec<f32>,
}

/// Smallest, mean and largest value of a series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    /// Smallest reading kept.
    pub min: f32,
    /// Mean of the readings kept.
    pub avg: f32,
    /// Largest reading kept.
    pub max: f32,
}

impl History {
    /// Records one sample, dropping the oldest value once full.
    pub fn push(&mut self, snapshot: &Snapshot) {
        push(&mut self.cpu_temperature, snapshot.cpu.temperature_c);
        push(&mut self.cpu_power, snapshot.cpu.power_w);
        push(&mut self.cpu_load, snapshot.cpu.usage_percent);
        push(&mut self.ram_used, snapshot.ram.map(|ram| ram.used_percent()));
        if let Some(gpu) = &snapshot.gpu {
            push(&mut self.gpu_temperature, gpu.temperature_c.map(|value| value as f32));
            push(&mut self.gpu_load, gpu.usage_percent.map(|value| value as f32));
            push(&mut self.gpu_power, gpu.power_w);
            push(&mut self.vram_used, gpu.vram_percent());
        }
    }
}

fn push(series: &mut Vec<f32>, value: Option<f32>) {
    let Some(value) = value else {
        return;
    };
    if series.len() == CAPACITY {
        series.remove(0);
    }
    series.push(value);
}

/// Smallest, mean and largest value of a series, when it has any readings.
pub fn stats(series: &[f32]) -> Option<Stats> {
    let mut smallest = f32::INFINITY;
    let mut largest = f32::NEG_INFINITY;
    let mut total = 0.0_f64;
    for value in series {
        smallest = smallest.min(*value);
        largest = largest.max(*value);
        total += f64::from(*value);
    }
    if series.is_empty() {
        return None;
    }
    Some(Stats {
        min: smallest,
        avg: (total / series.len() as f64) as f32,
        max: largest,
    })
}

/// The most recent value of a series, if any.
/// Newest value of a series, for a tile caption.
#[allow(dead_code)]
pub fn last(series: &[f32]) -> Option<f32> {
    series.last().copied()
}
