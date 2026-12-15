pub mod collector;
pub mod parser;

pub use collector::{collect_telemetry, invalidate_telemetry_cache, TelemetryError};
pub use parser::{
    parse_batched_sections, parse_device_props, parse_df_k, parse_display_info, parse_getprop_map,
    parse_meminfo, parse_wm_density, parse_wm_size, DeviceProps, DeviceTelemetry, DisplayInfo,
    MemoryInfo, StorageInfo, LOW_SPACE_THRESHOLD_BYTES, LOW_SPACE_THRESHOLD_PERCENT,
};
