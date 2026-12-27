/// CPU fallback renderer using tiny-skia. Placeholder for full implementation.
pub struct CpuBackend {
    pub available: bool,
}

impl CpuBackend {
    pub fn new() -> Self {
        Self { available: true }
    }
}
