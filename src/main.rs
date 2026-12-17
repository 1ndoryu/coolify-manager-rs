/*
 * Coolify Manager — punto de entrada del binario CLI/MCP.
 * Usa la libreria coolify_manager para toda la logica de negocio.
 * Solo el modulo cli es exclusivo del binario.
 */

mod app;
mod cli;

const MAIN_THREAD_STACK_SIZE: usize = 16 * 1024 * 1024;

fn main() {
    /* [105A-7] Clap + el enum grande del CLI pueden desbordar la pila por defecto en Windows. */
    let thread = std::thread::Builder::new()
        .name("coolify-manager-main".to_string())
        .stack_size(MAIN_THREAD_STACK_SIZE)
        .spawn(run_main);

    match thread {
        // sentinel-disable-next-line path-join-sin-canonicalize
        // FP: JoinHandle::join() de hilo, no Path::join() — sin segmento de ruta.
        Ok(handle) => match handle.join() {
            Ok(exit_code) => std::process::exit(exit_code),
            Err(_) => {
                eprintln!("Error: hilo principal de coolify-manager termino con panic");
                std::process::exit(1);
            }
        },
        Err(error) => {
            eprintln!("Error iniciando coolify-manager: {error}");
            std::process::exit(1);
        }
    }
}

fn run_main() -> i32 {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Error inicializando runtime async: {error}");
            return 1;
        }
    };

    runtime.block_on(app::async_main())
}
