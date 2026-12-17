/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

pub(super) async fn get_deployed_commit(ssh: &SshClient, container_id: &str) -> Result<String, CoolifyError> {
    let result = docker::docker_exec(
        ssh,
        container_id,
        "git rev-parse HEAD 2>/dev/null || echo unknown",
    )
    .await?;
    let commit = result.stdout.trim().to_string();
    if commit.is_empty() || commit == "unknown" {
        let label = docker::docker_exec(
            ssh,
            container_id,
            "cat /app/VERSION 2>/dev/null || echo unknown",
        )
        .await?;
        Ok(label.stdout.trim().to_string())
    } else {
        Ok(commit)
    }
}

pub(super) async fn get_quick_db_stats(
    ssh: &SshClient,
    stack_uuid: &str,
) -> Result<IncidentDbSummary, CoolifyError> {
    let (pg_container, db_user, db_name, _) = pg_utils::get_pg_credentials(ssh, stack_uuid).await?;

    let active_sql = "SELECT count(*) FROM pg_stat_activity WHERE state = 'active';";
    let active = pg_utils::run_pg_query(ssh, &pg_container, &db_user, &db_name, active_sql)
        .await
        .ok()
        .and_then(|s| s.trim().parse().ok());

    let long_sql = "SELECT pid, now() - query_start AS duration, left(query, 100) \
         FROM pg_stat_activity \
         WHERE state = 'active' AND now() - query_start > interval '5 seconds' \
         ORDER BY duration DESC LIMIT 10;";
    let long_running_raw = pg_utils::run_pg_query(ssh, &pg_container, &db_user, &db_name, long_sql)
        .await
        .unwrap_or_default();

    let long_running_queries: Vec<String> = long_running_raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(secrets::redact_text)
        .collect();

    Ok(IncidentDbSummary {
        active_connections: active,
        long_running_queries,
        error: None,
    })
}

pub(super) fn emit_report(
    report: &IncidentReport,
    json_output: bool,
    save_path: Option<&str>,
) -> Result<IncidentReport, CoolifyError> {
    if json_output {
        let json = serde_json::to_string_pretty(report).unwrap_or_default();
        println!("{}", json);
        if let Some(path) = save_path {
            std::fs::write(path, &json)?;
            eprintln!("Reporte guardado en: {}", path);
        }
    } else {
        print_investigate_human(report);
        if let Some(path) = save_path {
            let json = serde_json::to_string_pretty(report).unwrap_or_default();
            std::fs::write(path, &json)?;
            eprintln!("Reporte guardado en: {}", path);
        }
    }
    Ok(report.clone())
}

pub(super) fn print_investigate_human(report: &IncidentReport) {
    println!("═══════════════════════════════════════════════════");
    println!("  INCIDENT INVESTIGATE: {}", report.site_name);
    println!("  {}", report.timestamp);
    println!("  Duración: {}ms", report.investigation_duration_ms);
    println!("═══════════════════════════════════════════════════\n");

    if let Some(ref commit) = report.deployed_commit {
        println!("Commit desplegado: {}", commit);
    }

    if let Some(ref c) = report.container {
        println!("\n── Contenedor ──");
        println!("  ID:            {}", c.container_id);
        println!("  Estado:        {}", c.state);
        println!(
            "  Inicio:        {}",
            c.start_time.as_deref().unwrap_or("?")
        );
        println!("  Restart count: {}", c.restart_count);
        println!("  OOM killed:    {}", c.oom_killed);
        if let Some(ec) = c.exit_code {
            println!("  Exit code:     {}", ec);
        }
        if let Some(ref err) = c.error_message {
            println!("  Error:         {}", err);
        }
    }

    if !report.events.is_empty() {
        println!("\n── Eventos (últimas 48h): {} ──", report.events.len());
        for e in &report.events {
            println!(
                "  {} {} exit={}",
                e.timestamp,
                e.action,
                e.exit_code.map_or("-".into(), |c| c.to_string())
            );
        }
    }

    if !report.log_matches.is_empty() {
        println!("\n── Logs con patrones de incidente ──");
        for group in &report.log_matches {
            println!(
                "  '{}' → {} coincidencias",
                group.pattern, group.total_count
            );
        }
    }

    if let Some(ref h) = report.health {
        println!("\n── Health ──");
        println!("  HTTP OK:       {}", h.http_ok);
        if let Some(code) = h.status_code {
            println!("  Status code:   {}", code);
        }
        println!("  App OK:        {}", h.app_ok);
        println!("  Fatal logs:    {}", h.fatal_log_detected);
    }

    if let Some(ref db) = report.db_stats {
        println!("\n── DB Stats ──");
        if let Some(conn) = db.active_connections {
            println!("  Conexiones activas: {}", conn);
        }
        if !db.long_running_queries.is_empty() {
            println!("  Queries >5s:");
            for q in &db.long_running_queries {
                println!("    {}", q);
            }
        }
    }

    if !report.errors.is_empty() {
        println!("\n── Errores parciales ──");
        for e in &report.errors {
            println!("  [{}] {} ({}ms)", e.task_name, e.error, e.duration_ms);
        }
    }

    println!("\n═══════════════════════════════════════════════════");
}

