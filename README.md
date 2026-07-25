# Monitor de Sistema

Herramienta de monitoreo de rendimiento para Windows 11, inspirada en GNOME System Monitor. Escrita en Rust, con acceso directo a las APIs nativas de Windows (la misma familia de APIs que usa el Administrador de Tareas) en vez de WMI, para mantener el overhead propio bajo.

## Características

**Pestaña Recursos**
- CPU: uso en tiempo real por **cada núcleo lógico**, con gráfica histórica individual.
- Memoria: física, compromiso (commit) y caché, con histórico.
- Disco: throughput de lectura/escritura agregado, con histórico.
- Red: throughput de bajada/subida agregado (excluye loopback), con histórico.

**Pestaña Procesos**
- Lista completa de procesos (nombre, PID, % de CPU, memoria), ordenable por columna.
- Botón "Finalizar" por proceso, con diálogo de confirmación antes de terminar el proceso — no hay finalización sin confirmación explícita.

Muestreo a 1 muestra/segundo (igual que Task Manager por defecto), con 60 muestras de histórico (60s) por métrica.

## Requisitos

- Windows 11 (o Windows 10; usa APIs estables desde Vista/Win7).
- [Rust](https://rustup.rs) (toolchain `stable-x86_64-pc-windows-msvc`).
- **MSVC Build Tools**: el target `x86_64-pc-windows-msvc` necesita el linker de Visual Studio. Instalar "Visual Studio Build Tools" con el workload "Desktop development with C++" (`winget install Microsoft.VisualStudio.2022.BuildTools`, agregando el componente `Microsoft.VisualStudio.Workload.VCTools`).

## Compilar y ejecutar

```
cargo build --workspace
cargo run -p sysmon-app
```

> Si `cargo` falla al descargar dependencias con un error de revocación de certificado (`CRYPT_E_NO_REVOCATION_CHECK`), es un problema común en redes corporativas/proxies. Workaround: `export CARGO_HTTP_CHECK_REVOKE=false` antes de compilar.

## Arquitectura

Workspace de dos crates:

- **`crates/sysmon-core`** — motor de recolección de datos, sin dependencias de UI.
  - `cpu.rs` — % de uso por núcleo lógico vía `NtQuerySystemInformation(SystemProcessorPerformanceInformation)`.
  - `memory.rs` — `GlobalMemoryStatusEx` + `GetPerformanceInfo`.
  - `disk.rs` — throughput vía contadores PDH (`\PhysicalDisk(_Total)\...`).
  - `network.rs` — throughput vía `GetIfTable2` (IP Helper API), sumando adaptadores físicos activos.
  - `process.rs` — lista de procesos vía `NtQuerySystemInformation(SystemProcessInformation)`, y `terminate(pid)` vía `OpenProcess`/`TerminateProcess`.
  - `sampler.rs` — hilo de fondo que muestrea todo a 1Hz y publica un `SystemSnapshot` sin bloqueos vía `arc-swap`.
  - `snapshot.rs` — estructuras de datos compartidas (incluye el histórico circular `History`).
- **`crates/sysmon-app`** — interfaz gráfica con `egui`/`eframe` (backend `glow`, liviano — sin WebView ni motor web).
  - `app.rs` — pestañas Recursos/Procesos, estado de orden de la tabla, diálogo de confirmación de finalización.
  - `ui/*_view.rs` — una vista por métrica; `ui/process_view.rs` usa `egui_extras::TableBuilder`.

Detalles de diseño relevantes:
- El sampler de disco (PDH) puede tardar varios segundos en inicializar la primera vez; se construye en un hilo aparte para no bloquear el resto de métricas al arrancar.
- `SystemSnapshot.processes` es un `Arc<[ProcessInfo]>` (no `Vec`) para que clonar el snapshot cada segundo no copie la lista completa de procesos.
- `process.rs` lee `CreateTime`/`UserTime`/`KernelTime` desde bytes crudos dentro de un campo `Reserved1: [u8; 48]` — esos campos no están documentados en `winternl.h`, pero su offset es estable desde Windows Vista (mismo layout que usan Process Explorer/Process Hacker). Ver el comentario en `process.rs` antes de tocar esa función.

## Verificación manual

No hay suite de tests automatizados; la validación se hizo con binarios de ejemplo en `sysmon-core/examples/` y comparando visualmente contra el Administrador de Tareas:

```
cargo run -p sysmon-core --example cpu_probe      # % por núcleo por consola
cargo run -p sysmon-core --example full_probe     # CPU + memoria + disco + red
cargo run -p sysmon-core --example process_probe  # top procesos por CPU
```

## Notas / gotchas encontrados durante el desarrollo

- **Smart App Control**: si está activo en Windows, puede bloquear la ejecución de binarios recién compilados sin reputación conocida (`os error 4551`). No hay forma de evitarlo desde el código; hay que revisarlo en Configuración → Privacidad y seguridad → Seguridad de Windows.
- **Notepad de Windows 11 es de instancia única**: si se prueba la finalización de procesos con `notepad.exe`, Windows puede reutilizar una ventana ya abierta del usuario en vez de crear una nueva — usar un proceso genuinamente desechable (p. ej. `cmd.exe`) para pruebas.

## Roadmap (no implementado)

- Empaquetado como `.exe` distribuible / instalador.
- Sensores de temperatura y GPU.
