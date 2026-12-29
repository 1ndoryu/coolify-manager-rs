/* Tests del motor pier-tenant: validacion, slice, plan, scripts, parseo e informe. */

use super::deploy::informe_auditoria;
use super::tipos::TenantSpec;
use super::validacion::reporte_provision;
use super::{
    build_audit_script, build_provision_script, build_slice, parse_audit_output,
    parse_tenant_output, plan_audit, plan_provision, validar_tenant_id,
};


fn spec(id: &str, sites: &[&str]) -> TenantSpec {
    let sitios: Vec<String> = sites.iter().map(|site| site.to_string()).collect();
    TenantSpec::build(id, Some(id), 150, 512, 128, 256, &sitios).unwrap()
}

fn par() -> Vec<TenantSpec> {
    vec![spec("acme", &["blog"]), spec("globex", &["tienda"])]
}

#[test]
fn validar_tenant_id_acepta_y_rechaza() {
    assert_eq!(validar_tenant_id("acme").unwrap(), "acme");
    assert_eq!(validar_tenant_id("acme-2").unwrap(), "acme-2");
    assert!(validar_tenant_id("a1").is_ok());
    for malo in ["", "a", "-acme", "acme-", "Acme", "ac_me", "acme!", "a234567890123456789012345"] {
        assert!(validar_tenant_id(malo).is_err(), "debio rechazar '{malo}'");
    }
}

#[test]
fn build_valida_cuotas_y_sitios() {
    let sitios = vec!["blog".to_string()];
    assert!(TenantSpec::build("acme", None, 4, 512, 128, 256, &sitios).is_err());
    assert!(TenantSpec::build("acme", None, 801, 512, 128, 256, &sitios).is_err());
    assert!(TenantSpec::build("acme", None, 100, 31, 128, 256, &sitios).is_err());
    assert!(TenantSpec::build("acme", None, 100, 512, 7, 256, &sitios).is_err());
    assert!(TenantSpec::build("acme", None, 100, 512, 128, 0, &sitios).is_err());
    assert!(TenantSpec::build("acme", None, 100, 512, 128, 256, &[]).is_err());
    let ok = TenantSpec::build("acme", None, 100, 512, 128, 256, &sitios).unwrap();
    assert_eq!(ok.name, "acme");
    assert_eq!(ok.linux_user(), "pier-t-acme");
    assert_eq!(ok.slice(), "pier-t-acme.slice");
    assert_eq!(ok.network(), "pier-t-acme");
    assert_eq!(ok.root_dir(), "/srv/tenants/acme");
    assert_eq!(ok.data_dir("blog"), "/srv/tenants/acme/data/blog");
    assert_eq!(ok.backup_dir("blog"), "/srv/tenants/acme/backups/blog");
    assert_eq!(ok.sites_dir("blog"), "/srv/tenants/acme/sites/blog");
    assert_eq!(ok.huella().len(), 64);
}

#[test]
fn slice_tiene_cuotas_cgroups_v2() {
    let slice = build_slice(&spec("acme", &["blog"]));
    assert!(slice.contains("[Slice]\n"));
    assert!(slice.contains("CPUQuota=150%\n"));
    assert!(slice.contains("MemoryMax=512M\n"));
    assert!(slice.contains("TasksMax=128\n"));
    assert!(slice.contains("Before=slices.target\n"));
}

#[test]
fn plan_provision_cuatro_acciones_y_auditoria_de_lectura() {
    let acme = spec("acme", &["blog"]);
    let plan = plan_provision(&acme, "default").unwrap();
    let ids: Vec<&str> = plan.actions.iter().map(|accion| accion.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "tenant:acme:dirs",
            "tenant:acme:network",
            "tenant:acme:slice",
            "tenant:acme:user"
        ]
    );
    assert!(plan.actions.iter().all(|accion| accion.mutates));
    assert_eq!(plan.changes, 4);
    assert_eq!(plan.plan_hash.len(), 64);
    let otra = plan_provision(&acme, "default").unwrap();
    assert_eq!(plan.plan_hash, otra.plan_hash);

    let auditoria = plan_audit(&par(), "default").unwrap();
    assert_eq!(auditoria.actions.len(), 2);
    assert!(auditoria.actions.iter().all(|accion| !accion.mutates));
    assert_eq!(auditoria.actions[1].id, "tenant:globex:audit");
}

#[test]
fn provision_script_es_idempotente_y_aislado() {
    let acme = spec("acme", &["blog"]);
    let script = build_provision_script(&acme);
    for esperado in [
        "TENANT_STATUS unchanged",
        "TENANT_STATUS provisioned",
        "huella='",
        ".pier-tenant",
        "groupadd --system \"$user\"",
        "useradd --system --gid \"$user\"",
        "chmod 750 \"$tenant_root\" \"$tenant_root/data\" \"$tenant_root/sites\"",
        "chmod 700 \"$tenant_root/backups\"",
        "chmod 755 \"$tenant_root/sites/blog\"",
        "chown \"$user:$user\" \"$tenant_root/data/blog\" \"$tenant_root/backups/blog\"",
        "docker network create --driver bridge --label \"pier.tenant=$tenant\" \"$network\"",
        "slice='pier-t-acme.slice'",
    ] {
        assert!(script.contains(esperado), "falta: {esperado}");
    }
    assert!(!script.contains("chown \"$user:$user\" \"$tenant_root/sites/blog\""));
    assert_eq!(script.matches("TENANT_STATUS").count(), 2);
}

#[test]
fn audit_script_verifica_frontera_cuotas_red_y_unidad() {
    let specs = par();
    let script = build_audit_script(&specs);
    for esperado in [
        "probar() { su -s /bin/sh \"$1\" -c \"ls '$2'\" >/dev/null 2>&1; }",
        "check_dir root \"$tenant_root\" 750 \"$user\"",
        "check_dir backups \"$tenant_root/backups\" 700 \"$user\"",
        "check_dir sites/blog \"$tenant_root/sites/blog\" 755 root",
        "grep -qx 'CPUQuota=150%'",
        "grep -qx 'Slice=pier-t-acme.slice' \"$unit_site\"",
        "grep -qx \"ReadWritePaths=$root/srv/tenants/acme/data/blog\" \"$unit_site\"",
        "PROBE acme globex/root denegado",
        "PROBE globex acme/backups denegado",
        "CROSSING $tenant permisos_abiertos",
        "CROSSING $tenant dueno_ajeno",
        "CROSSING acme red_cruzada",
        "CROSSING acme unidad_cruzada",
        "CROSSING acme acceso_cruzado",
        "AUDIT_STATUS ok",
        "AUDIT_STATUS degraded",
    ] {
        assert!(script.contains(esperado), "falta: {esperado}");
    }
}

#[test]
fn scripts_generados_tienen_sintaxis_bash_valida() {
    let dir = tempfile::tempdir().unwrap();
    let casos = vec![
        ("provision-acme", build_provision_script(&spec("acme", &["blog"]))),
        (
            "provision-dos",
            build_provision_script(&spec("globex-2", &["tienda", "api"])),
        ),
        ("audit-dos", build_audit_script(&par())),
        ("audit-uno", build_audit_script(&[spec("acme", &["blog"])])),
    ];
    for (nombre, script) in casos {
        let ruta = dir.path().join(format!("{nombre}.sh"));
        std::fs::write(&ruta, &script).unwrap();
        let salida = std::process::Command::new("bash")
            .arg("-n")
            .arg(&ruta)
            .output()
            .unwrap();
        assert!(
            salida.status.success(),
            "bash -n fallo para {nombre}: {}",
            String::from_utf8_lossy(&salida.stderr)
        );
    }
}

#[test]
fn parse_tenant_output_lee_estado_y_cierre() {
    let salida = parse_tenant_output(
        "TENANT_STATUS=provisioned\nTENANT=acme\nUSER=pier-t-acme\nSLICE=pier-t-acme.slice\nNETWORK=pier-t-acme\nROOT=/srv/tenants/acme\nSITES=1\n",
    );
    assert_eq!(salida.status, "provisioned");
    assert_eq!(salida.tenant, "acme");
    assert_eq!(salida.user, "pier-t-acme");
    assert_eq!(salida.slice, "pier-t-acme.slice");
    assert_eq!(salida.network, "pier-t-acme");
    assert_eq!(salida.root, "/srv/tenants/acme");
    assert_eq!(salida.sites, 1);
    let fallo = parse_tenant_output("TENANT_STATUS=failed\nREASON=sin_red\n");
    assert_eq!(fallo.reason.as_deref(), Some("sin_red"));
}

#[test]
fn parse_audit_output_cuenta_cruces_hallazgos_y_disco() {
    let raw = "AUDIT_TENANT acme\nSITE acme blog\nDIR acme root ok 750 pier-t-acme\nSLICE acme ok\nDISK acme 4 256 ok\nDISK globex 3 2 over\nCROSSING acme acceso_cruzado globex/root\nCROSSING globex red_cruzada blog-abc:acme\nFINDING globex cuota tasks\nPROBE acme globex/root acceso\nAUDIT_STATUS ok\n";
    let salida = parse_audit_output(raw);
    assert_eq!(salida.status, "ok");
    assert_eq!(salida.ids, vec!["acme".to_string()]);
    assert_eq!(salida.sitios, vec![("acme".to_string(), "blog".to_string())]);
    assert_eq!(salida.discos.len(), 2);
    assert_eq!(salida.discos[1], ("globex".to_string(), 3, 2));
    let cruces: Vec<_> = salida.hallazgos.iter().filter(|h| h.cruce).collect();
    assert_eq!(cruces.len(), 2);
    assert_eq!(cruces[0].tipo, "acceso_cruzado");
    assert_eq!(cruces[0].detalle, "globex/root");
    assert_eq!(cruces[1].detalle, "blog-abc:acme");
    let internos: Vec<_> = salida.hallazgos.iter().filter(|h| !h.cruce).collect();
    assert_eq!(internos.len(), 2);
    assert_eq!(internos[0].tipo, "disco_excedido");
    assert_eq!(internos[1].tipo, "cuota");
}

#[test]
fn informe_auditoria_ok_exige_cero_cruces_y_estado_ok() {
    let specs = par();
    let limpio = "AUDIT_TENANT acme\nAUDIT_TENANT globex\nDISK acme 4 256 ok\nDISK globex 1 2 ok\nAUDIT_STATUS ok\n";
    let reporte = informe_auditoria("default", "203.0.113.10", &specs, parse_audit_output(limpio));
    assert!(reporte.ok);
    assert_eq!(reporte.crossings, 0);
    assert_eq!(reporte.tenants.len(), 2);
    assert_eq!(reporte.tenants[0].disk_used_mb, 4);
    assert_eq!(reporte.tenants[1].disk_mb, 2);
    assert_eq!(reporte.status, "ok");

    let cruzado = "AUDIT_TENANT acme\nAUDIT_TENANT globex\nCROSSING acme acceso_cruzado globex/root\nAUDIT_STATUS ok\n";
    let reporte = informe_auditoria("default", "203.0.113.10", &specs, parse_audit_output(cruzado));
    assert!(!reporte.ok);
    assert_eq!(reporte.crossings, 1);
    assert!(!reporte.tenants[0].ok);
    assert_eq!(reporte.tenants[0].findings, vec!["acceso_cruzado: globex/root".to_string()]);

    let degradado = "AUDIT_TENANT acme\nAUDIT_TENANT globex\nAUDIT_STATUS degraded\n";
    let reporte = informe_auditoria("default", "203.0.113.10", &specs, parse_audit_output(degradado));
    assert!(!reporte.ok);
    assert_eq!(reporte.status, "degraded");
    assert!(reporte.notes.iter().any(|nota| nota.contains("degradada")));

    let sin_globex = "AUDIT_TENANT acme\nAUDIT_STATUS ok\n";
    let reporte = informe_auditoria("default", "203.0.113.10", &specs, parse_audit_output(sin_globex));
    assert!(!reporte.ok);
    assert!(!reporte.tenants[1].ok);
}

#[test]
fn reporte_provision_refleja_estado_y_cuotas() {
    let acme = spec("acme", &["blog"]);
    let salida = parse_tenant_output("TENANT_STATUS=unchanged\nTENANT=acme\n");
    let reporte = reporte_provision("default", "203.0.113.10", &acme, salida);
    assert_eq!(reporte.status, "unchanged");
    assert_eq!(reporte.user, "pier-t-acme");
    assert_eq!(reporte.root, "/srv/tenants/acme");
    assert!(reporte.notes[0].contains("sin cambios"));
    assert!(reporte.quotas.contains("cpu 150%"));
    let nuevo = reporte_provision(
        "default",
        "203.0.113.10",
        &acme,
        parse_tenant_output("TENANT_STATUS=provisioned\n"),
    );
    assert_eq!(nuevo.status, "provisioned");
    assert_eq!(nuevo.notes.len(), 2);
}
