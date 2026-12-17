/* Metodos de Settings y expansion de entorno, en modulo propio. */
use super::*;

impl Settings {
    /// Carga la configuracion desde settings.json con expansion de variables de entorno.
    pub fn load(config_path: &Path) -> std::result::Result<Self, CoolifyError> {
        if !config_path.exists() {
            return Err(ConfigError::FileNotFound {
                path: config_path.display().to_string(),
            }
            .into());
        }

        let raw =
            std::fs::read_to_string(config_path).map_err(|e| ConfigError::Parse(e.to_string()))?;
        let expanded = expand_env_vars(&raw);
        let settings: Settings =
            serde_json::from_str(&expanded).map_err(|e| ConfigError::Parse(e.to_string()))?;

        Ok(settings)
    }

    /// Carga con cache global (una sola lectura por proceso).
    pub fn load_cached(config_path: &Path) -> std::result::Result<&'static Settings, CoolifyError> {
        if let Some(cached) = CONFIG_CACHE.get() {
            return Ok(cached);
        }
        let settings = Self::load(config_path)?;
        /* get_or_init es atomico: si otro hilo inicializo primero (o si esta es la
         * primera inicializacion) siempre devuelve el valor vigente, sin `set` + `get`
         * consecutivos ni expect sobre un estado que dependia del orden de hilos. */
        Ok(CONFIG_CACHE.get_or_init(|| settings))
    }

    /// Busca un sitio por nombre.
    pub fn get_site(&self, name: &str) -> std::result::Result<&SiteConfig, CoolifyError> {
        self.sitios
            .iter()
            .find(|s| s.nombre == name)
            .ok_or_else(|| CoolifyError::SiteNotFound(name.to_string()))
    }

    /// Busca un servidor Minecraft por nombre.
    pub fn get_minecraft(&self, name: &str) -> std::result::Result<&MinecraftServer, CoolifyError> {
        self.minecraft
            .iter()
            .find(|m| m.server_name == name)
            .ok_or_else(|| CoolifyError::SiteNotFound(format!("minecraft:{name}")))
    }

    pub fn get_target(
        &self,
        name: &str,
    ) -> std::result::Result<&DeploymentTargetConfig, CoolifyError> {
        self.targets
            .iter()
            .find(|target| target.name == name)
            .ok_or_else(|| {
                CoolifyError::Validation(format!("Destino '{name}' no encontrado en targets"))
            })
    }

    pub fn get_dns_provider(
        &self,
        name: &str,
    ) -> std::result::Result<&DnsProviderConfig, CoolifyError> {
        self.dns_providers
            .iter()
            .find(|provider| provider.name == name)
            .ok_or_else(|| {
                CoolifyError::Validation(format!(
                    "Proveedor DNS '{name}' no encontrado en dnsProviders"
                ))
            })
    }

    pub fn default_target(&self) -> DeploymentTargetConfig {
        DeploymentTargetConfig {
            name: "default".to_string(),
            vps: self.vps.clone(),
            coolify: self.coolify.clone(),
            maintenance_policy: None,
            security_policy: None,
            host_profile: None,
        }
    }

    pub fn resolve_site_target(
        &self,
        site: &SiteConfig,
    ) -> std::result::Result<DeploymentTargetConfig, CoolifyError> {
        match site.target.as_deref() {
            Some(name) => Ok(self.get_target(name)?.clone()),
            None => Ok(self.default_target()),
        }
    }

    /// Sitios de muestra del target: los de `maintenancePolicy.sampleSites` o, si no hay, todos los del target.
    pub fn sample_sites_for_target(
        &self,
        target_name: &str,
        policy: Option<&MaintenancePolicyConfig>,
    ) -> std::result::Result<Vec<&SiteConfig>, CoolifyError> {
        if let Some(policy) = policy.filter(|policy| !policy.sample_sites.is_empty()) {
            return policy
                .sample_sites
                .iter()
                .map(|site_name| self.get_site(site_name))
                .collect();
        }

        let mut sites = Vec::new();
        for site in &self.sitios {
            if self.resolve_site_target(site)?.name == target_name {
                sites.push(site);
            }
        }
        Ok(sites)
    }

    /// Obtiene el password de DB de forma segura (env var > config).
    pub fn get_db_password(&self, site_name: &str) -> SecretString {
        let env_key = format!("DB_PASSWORD_{}", site_name.to_uppercase().replace('-', "_"));
        if let Ok(val) = std::env::var(&env_key) {
            return SecretString::from(val);
        }
        if let Ok(val) = std::env::var("COOLIFY_DB_PASSWORD") {
            return SecretString::from(val);
        }
        SecretString::from(self.wordpress.db_password.clone())
    }

    /// Resuelve la ruta al archivo de configuracion.
    pub fn resolve_config_path(explicit: Option<&Path>) -> PathBuf {
        /* [105A-7] Tauri dev ejecuta el binario desde CARGO_TARGET_DIR; la config vive en el repo. */
        Self::resolve_config_path_with_sources(
            explicit,
            std::env::var_os("COOLIFY_MANAGER_CONFIG").map(PathBuf::from),
            std::env::current_dir().ok(),
            std::env::current_exe().ok(),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        )
    }

    pub(super) fn resolve_config_path_with_sources(
        explicit: Option<&Path>,
        env_override: Option<PathBuf>,
        current_dir: Option<PathBuf>,
        current_exe: Option<PathBuf>,
        manifest_dir: PathBuf,
    ) -> PathBuf {
        if let Some(path) = explicit {
            return path.to_path_buf();
        }

        if let Some(path) = env_override {
            return path;
        }

        /* [310A-3] El orden importa. `manifest_dir` se hornea en el binario al
         * compilarlo, y desde el 2026-10-16 el .exe se compila en la VPS 89
         * (`/var/tmp/coolify-manager-rs/fuente`): en el portatil ese candidato
         * apunta a una ruta que no existe. Va ultimo, y el aviso final nombra
         * una ruta de la maquina que ejecuta, no la de la que compila (el
         * 2026-10-18 un redeploy de emergencia fallo por esto). */
        let mut candidates = Vec::new();

        if let Some(dir) = current_dir.as_deref() {
            append_config_candidates(&mut candidates, dir);
        }

        if let Some(exe_dir) = current_exe.as_deref().and_then(Path::parent) {
            append_config_candidates(&mut candidates, exe_dir);
        }

        append_config_candidates(&mut candidates, &manifest_dir);

        candidates
            .iter()
            .find(|candidate| candidate.exists())
            .cloned()
            .unwrap_or_else(|| {
                /* El arbol de compilacion solo vale como aviso si existe en
                 * esta maquina; si no, se nombra la ruta del cwd. */
                let base = if manifest_dir.is_dir() {
                    manifest_dir
                } else {
                    current_dir.unwrap_or_else(|| PathBuf::from("."))
                };
                base.join("config").join("settings.json")
            })
    }

    /// Agrega un sitio nuevo a la configuracion y persiste a disco.
    pub fn add_site(
        &mut self,
        site: SiteConfig,
        config_path: &Path,
    ) -> std::result::Result<(), CoolifyError> {
        if self.sitios.iter().any(|s| s.nombre == site.nombre) {
            return Err(CoolifyError::Validation(format!(
                "Sitio '{}' ya existe en configuracion",
                site.nombre
            )));
        }
        self.sitios.push(site);
        self.save(config_path)
    }

    /// Actualiza un sitio existente (placeholder con stackUuid vacio) y persiste a disco.
    pub fn update_site(
        &mut self,
        site: SiteConfig,
        config_path: &Path,
    ) -> std::result::Result<(), CoolifyError> {
        if let Some(existing) = self.sitios.iter_mut().find(|s| s.nombre == site.nombre) {
            *existing = site;
        } else {
            return Err(CoolifyError::Validation(format!(
                "Sitio '{}' no encontrado para actualizar",
                site.nombre
            )));
        }
        self.save(config_path)
    }

    /// Elimina un sitio de la configuracion y persiste a disco.
    /// [119A-2] Solo se usa tras un borrado remoto verificado (`delete-site`):
    /// el sitio debe haber desaparecido de Coolify (404) antes de llamar aquí.
    pub fn remove_site(
        &mut self,
        site_name: &str,
        config_path: &Path,
    ) -> std::result::Result<(), CoolifyError> {
        let antes = self.sitios.len();
        self.sitios.retain(|s| s.nombre != site_name);
        if self.sitios.len() == antes {
            return Err(CoolifyError::Validation(format!(
                "Sitio '{site_name}' no encontrado para eliminar"
            )));
        }
        self.save(config_path)
    }

    /// Persiste la configuracion actual a disco.
    pub fn save(&self, config_path: &Path) -> std::result::Result<(), CoolifyError> {
        let json =
            serde_json::to_string_pretty(self).map_err(|e| ConfigError::Parse(e.to_string()))?;
        std::fs::write(config_path, json)?;
        Ok(())
    }
}

fn append_config_candidates(candidates: &mut Vec<PathBuf>, start_dir: &Path) {
    for ancestor in start_dir.ancestors() {
        let candidate = ancestor.join("config").join("settings.json");
        if !candidates.iter().any(|existing| existing == &candidate) {
            candidates.push(candidate);
        }
    }
}

/// Regex del patron `${VAR_NAME}`.
/// El literal es constante y valido, asi que el motor no puede rechazarlo; si alguna
/// vez lo hiciera, `expand_env_vars` devuelve el texto sin expandir en vez de entrar
/// en panico durante la carga de configuracion.
fn env_var_regex() -> Option<&'static regex::Regex> {
    static RE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"\$\{([^}]+)\}").ok())
        .as_ref()
}

/// Expande patrones `${VAR_NAME}` con valores de variables de entorno.
pub(super) fn expand_env_vars(input: &str) -> String {
    let Some(re) = env_var_regex() else {
        return input.to_string();
    };
    re.replace_all(input, |caps: &regex::Captures| {
        let var_name = &caps[1];
        std::env::var(var_name).unwrap_or_else(|_| {
            tracing::warn!("Variable de entorno '{var_name}' no definida, dejando vacio");
            String::new()
        })
    })
    .to_string()
}

