use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::core::PCWSTR;

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Sampler basado en contadores PDH sobre la instancia agregada `_Total`,
/// que ya suma todos los discos físicos — evita reimplementar el diff
/// manual de `IOCTL_DISK_PERFORMANCE` por volumen.
pub struct DiskSampler {
    query: PDH_HQUERY,
    read_counter: PDH_HCOUNTER,
    write_counter: PDH_HCOUNTER,
}

// Los handles PDH son punteros opacos del sistema operativo: es válido
// moverlos entre hilos siempre que, como aquí, un único hilo los use a la
// vez (se construyen en un hilo de inicialización y luego pasan a ser
// propiedad exclusiva del hilo de muestreo).
unsafe impl Send for DiskSampler {}

impl DiskSampler {
    pub fn new() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }

        let read_path = wide_null(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
        let write_path = wide_null(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec");

        let mut read_counter = PDH_HCOUNTER::default();
        let mut write_counter = PDH_HCOUNTER::default();

        let status_r = unsafe {
            PdhAddEnglishCounterW(query, PCWSTR(read_path.as_ptr()), 0, &mut read_counter)
        };
        let status_w = unsafe {
            PdhAddEnglishCounterW(query, PCWSTR(write_path.as_ptr()), 0, &mut write_counter)
        };

        if status_r != 0 || status_w != 0 {
            unsafe { PdhCloseQuery(query) };
            return None;
        }

        // PDH necesita una primera colección como punto de referencia antes
        // de que los contadores de tasa (bytes/seg) produzcan datos válidos.
        unsafe { PdhCollectQueryData(query) };

        Some(Self {
            query,
            read_counter,
            write_counter,
        })
    }

    fn formatted(&self, counter: PDH_HCOUNTER) -> f32 {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        let status =
            unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value) };
        if status != 0 {
            return 0.0;
        }
        unsafe { value.Anonymous.doubleValue as f32 }
    }

    /// Devuelve (bytes/seg lectura, bytes/seg escritura).
    pub fn sample(&self) -> (f32, f32) {
        unsafe { PdhCollectQueryData(self.query) };
        (
            self.formatted(self.read_counter),
            self.formatted(self.write_counter),
        )
    }
}

impl Drop for DiskSampler {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
