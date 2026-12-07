use domain::docker::{
    validate_image_name, validate_port_mapping, validate_volume_mount, DANGEROUS_CAPS,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DockerError {
    #[error("REJECTED_POLICY: {0}")]
    RejectedPolicy(String),
    #[error("YAML compose tidak valid: {0}")]
    InvalidYaml(#[from] serde_yaml::Error),
    #[error("Docker daemon error: {0}")]
    Daemon(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Deserialize)]
pub struct ComposeSpec {
    pub services: BTreeMap<String, ServiceSpec>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ServiceSpec {
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub privileged: bool,
    pub network_mode: Option<String>,
    pub pid: Option<String>,
    pub ipc: Option<String>,
    #[serde(default)]
    pub cap_add: Vec<String>,
    #[serde(default)]
    pub ports: Vec<String>,
    #[serde(default)]
    pub volumes: Vec<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
}

/// Validasi kebijakan keamanan Compose (`SEC-T05` & `SEC-T09`).
pub fn validate_compose(tenant: &str, yaml: &str) -> Result<ComposeSpec, DockerError> {
    if yaml.trim().is_empty() || yaml.len() > 64 * 1024 {
        return Err(DockerError::RejectedPolicy(
            "compose YAML kosong atau > 64 KB".into(),
        ));
    }
    let spec: ComposeSpec = serde_yaml::from_str(yaml)?;
    if spec.services.is_empty() {
        return Err(DockerError::RejectedPolicy(
            "services tidak boleh kosong".into(),
        ));
    }
    for (svc_name, svc) in &spec.services {
        validate_image_name(&svc.image)
            .map_err(|e| DockerError::RejectedPolicy(format!("{svc_name}: {e}")))?;
        if svc.privileged {
            return Err(DockerError::RejectedPolicy(format!(
                "{svc_name}: privileged: true dilarang"
            )));
        }
        if let Some(net) = &svc.network_mode {
            if net == "host" || net.starts_with("container:") {
                return Err(DockerError::RejectedPolicy(format!(
                    "{svc_name}: network_mode '{net}' dilarang"
                )));
            }
        }
        if svc.pid.as_deref() == Some("host") || svc.ipc.as_deref() == Some("host") {
            return Err(DockerError::RejectedPolicy(format!(
                "{svc_name}: host pid/ipc namespace dilarang"
            )));
        }
        for cap in &svc.cap_add {
            let up = cap.trim().to_ascii_uppercase();
            if DANGEROUS_CAPS.contains(&up.as_str()) {
                return Err(DockerError::RejectedPolicy(format!(
                    "{svc_name}: capability '{up}' dilarang"
                )));
            }
        }
        for port in &svc.ports {
            validate_port_mapping(port)
                .map_err(|e| DockerError::RejectedPolicy(format!("{svc_name}: {e}")))?;
        }
        for vol in &svc.volumes {
            validate_volume_mount(tenant, vol)
                .map_err(|e| DockerError::RejectedPolicy(format!("{svc_name}: {e}")))?;
        }
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_t05_t09_rejects_unsafe_compose_and_accepts_loopback() {
        let priv_yaml = "services:\n  web:\n    image: nginx:alpine\n    privileged: true\n";
        assert!(validate_compose("acme", priv_yaml).is_err());

        let sock_yaml = "services:\n  web:\n    image: nginx:alpine\n    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock\n";
        assert!(validate_compose("acme", sock_yaml).is_err());

        let pub_port =
            "services:\n  web:\n    image: nginx:alpine\n    ports:\n      - \"8080:80\"\n";
        assert!(validate_compose("acme", pub_port).is_err());

        let safe_yaml = "services:\n  web:\n    image: nginx:alpine\n    ports:\n      - \"127.0.0.1:8081:80\"\n    volumes:\n      - web_data:/usr/share/nginx/html\n";
        assert!(validate_compose("acme", safe_yaml).is_ok());
    }
}
