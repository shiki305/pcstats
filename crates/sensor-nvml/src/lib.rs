//! NVIDIA GPU sensors via NVML.
//!
//! NVML is the user-mode library that ships with the GeForce driver
//! (`nvml.dll` in `System32`). It needs no kernel driver of our own and no
//! elevation. Everything here only reads, except [`GpuSensors::set_power_limit`],
//! which the caller runs on an explicit user action and undoes afterwards.
//!
//! Metrics the card does not support come back as `NvmlError::NotSupported`.
//! Callers should hide such a reading rather than treat it as a failure.

use nvml_wrapper::Device;
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::enums::device::SampleValue;
use nvml_wrapper::error::NvmlError;
use nvml_wrapper::structs::device::FieldId;
use nvml_wrapper::sys_exports::field_id::NVML_FI_DEV_MEMORY_TEMP;

/// One NVIDIA GPU, bound by index.
pub struct GpuSensors {
    nvml: Nvml,
    index: u32,
    name: String,
}

impl GpuSensors {
    /// Initialise NVML and bind to the GPU at `index`.
    pub fn open(index: u32) -> Result<Self, NvmlError> {
        let nvml = Nvml::init()?;
        let name = nvml.device_by_index(index)?.name()?;
        Ok(Self { nvml, index, name })
    }

    /// How many NVIDIA GPUs NVML can see.
    pub fn device_count() -> Result<u32, NvmlError> {
        Nvml::init()?.device_count()
    }

    /// Marketing name, e.g. `NVIDIA GeForce RTX 3050`.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn device(&self) -> Result<Device<'_>, NvmlError> {
        self.nvml.device_by_index(self.index)
    }

    /// GPU core (edge) temperature in degrees Celsius.
    pub fn core_temperature(&self) -> Result<u32, NvmlError> {
        self.device()?.temperature(TemperatureSensor::Gpu)
    }

    /// Memory-junction temperature in degrees Celsius, when reported.
    ///
    /// NVML exposes no dedicated sensor for this; it comes from field value
    /// 82. Many cards — the RTX 3050 included — do not report it, which is
    /// `Ok(None)`, not an error.
    pub fn memory_temperature(&self) -> Result<Option<u32>, NvmlError> {
        let samples = self
            .device()?
            .field_values_for(&[FieldId(NVML_FI_DEV_MEMORY_TEMP)])?;
        let Some(sample) = samples.into_iter().next() else {
            return Ok(None);
        };
        match sample {
            Err(NvmlError::NotSupported) => Ok(None),
            Err(e) => Err(e),
            Ok(sample) => match sample.value {
                Err(NvmlError::NotSupported) => Ok(None),
                Err(e) => Err(e),
                Ok(SampleValue::U32(v)) => Ok(Some(v)),
                Ok(SampleValue::U64(v)) => Ok(Some(v as u32)),
                Ok(SampleValue::I64(v)) => Ok(Some(v as u32)),
                Ok(SampleValue::F64(v)) => Ok(Some(v as u32)),
            },
        }
    }

    /// `(gpu, memory)` utilisation percentages.
    pub fn utilization(&self) -> Result<(u32, u32), NvmlError> {
        let u = self.device()?.utilization_rates()?;
        Ok((u.gpu, u.memory))
    }

    /// Streaming-multiprocessor clock in MHz.
    pub fn clock_sm_mhz(&self) -> Result<u32, NvmlError> {
        self.device()?.clock_info(Clock::SM)
    }

    /// Memory clock in MHz.
    pub fn clock_memory_mhz(&self) -> Result<u32, NvmlError> {
        self.device()?.clock_info(Clock::Memory)
    }

    /// Instantaneous board power draw in milliwatts.
    pub fn power_milliwatts(&self) -> Result<u32, NvmlError> {
        self.device()?.power_usage()
    }

    /// Enforced power limit in milliwatts.
    pub fn power_limit_milliwatts(&self) -> Result<u32, NvmlError> {
        self.device()?.enforced_power_limit()
    }

    /// Smallest and largest power limit the driver accepts, in milliwatts.
    ///
    /// Low-power cards often report the same value for both, which means the
    /// limit cannot be moved at all.
    pub fn power_limit_range(&self) -> Result<(u32, u32), NvmlError> {
        let constraints = self.device()?.power_management_limit_constraints()?;
        Ok((constraints.min_limit, constraints.max_limit))
    }

    /// The limit the driver applies when nothing overrides it, in milliwatts.
    pub fn power_limit_default(&self) -> Result<u32, NvmlError> {
        self.device()?.power_management_limit_default()
    }

    /// Set the enforced power limit, in milliwatts.
    ///
    /// The only call here that changes the card. It is not persistent: the
    /// driver forgets it at the next reboot, and the caller is responsible for
    /// putting the default back.
    pub fn set_power_limit(&self, milliwatts: u32) -> Result<(), NvmlError> {
        let mut device = self.device()?;
        device.set_power_management_limit(milliwatts)
    }

    /// `(used, total)` frame-buffer bytes.
    pub fn memory_bytes(&self) -> Result<(u64, u64), NvmlError> {
        let m = self.device()?.memory_info()?;
        Ok((m.used, m.total))
    }

    /// Fan duty cycle in percent.
    pub fn fan_percent(&self) -> Result<u32, NvmlError> {
        self.device()?.fan_speed(0)
    }
}
