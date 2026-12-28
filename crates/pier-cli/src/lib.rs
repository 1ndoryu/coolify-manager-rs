#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
/*
 * pier-cli — binario pier (y alias de compatibilidad coolify-manager).
 * Toda la logica de negocio vive en las crates pier-*.
 */

pub mod app;
pub mod cli;

const MAIN_THREAD_STACK_SIZE: usize = 16 * 1024 * 1024;

/// Punto de entrada compartido por los binarios pier y coolify-manager.
pub fn run() -> i32 {
    /* [105A-7] Clap + el enum grande del CLI pueden desbordar la pila por defecto en Windows. */
    let thread = std::thread::Builder::new()
        .name("pier-main".to_string())
        .stack_size(MAIN_THREAD_STACK_SIZE)
        .spawn(run_main);

    match thread {
        Ok(handle) => match handle.join() {
            Ok(exit_code) => exit_code,
            Err(_) => {
                eprintln!("Error: hilo principal de pier termino con panic");
                1
            }
        },
        Err(error) => {
            eprintln!("Error iniciando pier: {error}");
            1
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
