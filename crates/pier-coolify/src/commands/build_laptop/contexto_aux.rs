/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

/* git sin shell (los argumentos no se interpretan) y con timeout. Devuelve la salida
 * cruda: el llamador decide si el código de salida importa (cat-file -e). */
pub(super) async fn git(
    cwd: Option<&Path>,
    args: &[&str],
    etiqueta: &str,
) -> std::result::Result<std::process::Output, CoolifyError> {
    let mut cmd = tokio::process::Command::new("git"); // sentinela-ok(shell-interpolado): git sin shell; -C es directorio de git, no flag -c de shell
    if let Some(dir) = cwd {
        cmd.arg("-C").arg(dir);
    }
    cmd.args(args).kill_on_drop(true);
    tokio::time::timeout(Duration::from_secs(TIMEOUT_GIT_SECS), cmd.output())
        .await
        .map_err(|_| {
            CoolifyError::Validation(format!("git {etiqueta} superó {TIMEOUT_GIT_SECS} s"))
        })?
        .map_err(|e| {
            CoolifyError::Validation(format!(
                "git {etiqueta} no se pudo lanzar (¿git instalado?): {e}"
            ))
        })
}

/* Stdout sin espacios si git terminó bien; si no, stderr completo. */
pub(super) fn exito(
    salida: std::process::Output,
    etiqueta: &str,
) -> std::result::Result<String, CoolifyError> {
    if !salida.status.success() {
        return Err(CoolifyError::Validation(format!(
            "git {etiqueta} falló:\n{}",
            String::from_utf8_lossy(&salida.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&salida.stdout).trim().to_string())
}

