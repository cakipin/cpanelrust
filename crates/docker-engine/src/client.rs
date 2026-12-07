use crate::policy::{validate_compose, DockerError};
use bollard::{
    container::{
        Config, CreateContainerOptions, ListContainersOptions, RemoveContainerOptions,
        RestartContainerOptions, StartContainerOptions, StopContainerOptions,
    },
    image::CreateImageOptions,
    models::{HostConfig, PortBinding},
    Docker,
};
use domain::docker::{validate_container_action, validate_port_mapping, validate_project_name};
use domain::site::validate_tenant_name;
use futures_util::TryStreamExt;
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub tenant: String,
    pub project: String,
}

pub struct DockerManager {
    docker: Result<Docker, String>,
}

impl Default for DockerManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DockerManager {
    pub fn new() -> Self {
        Self {
            docker: Docker::connect_with_local_defaults().map_err(|e| e.to_string()),
        }
    }

    fn client(&self) -> Result<&Docker, DockerError> {
        self.docker
            .as_ref()
            .map_err(|e| DockerError::Daemon(e.clone()))
    }

    pub async fn list_containers(
        &self,
        tenant_filter: Option<&str>,
    ) -> Result<Vec<ContainerInfo>, DockerError> {
        let docker = self.client()?;
        let mut filters = HashMap::new();
        filters.insert(
            "label".to_string(),
            vec!["cpanelrust.managed=true".to_string()],
        );
        let opts = ListContainersOptions {
            all: true,
            filters,
            ..Default::default()
        };
        let list = docker
            .list_containers(Some(opts))
            .await
            .map_err(|e| DockerError::Daemon(e.to_string()))?;
        let mut out = Vec::new();
        for c in list {
            let labels = c.labels.unwrap_or_default();
            let tenant = labels.get("cpanelrust.tenant").cloned().unwrap_or_default();
            if let Some(tf) = tenant_filter {
                if tenant != tf {
                    continue;
                }
            }
            out.push(ContainerInfo {
                id: c.id.unwrap_or_default(),
                name: c
                    .names
                    .unwrap_or_default()
                    .first()
                    .cloned()
                    .unwrap_or_default(),
                image: c.image.unwrap_or_default(),
                state: c.state.unwrap_or_default(),
                status: c.status.unwrap_or_default(),
                tenant,
                project: labels
                    .get("cpanelrust.project")
                    .cloned()
                    .unwrap_or_default(),
            });
        }
        Ok(out)
    }

    pub async fn deploy_compose(
        &self,
        base_dir: &Path,
        tenant: &str,
        project_name: &str,
        yaml: &str,
        dry_run: bool,
    ) -> Result<Vec<String>, DockerError> {
        validate_tenant_name(tenant).map_err(|e| DockerError::RejectedPolicy(e.to_string()))?;
        validate_project_name(project_name)
            .map_err(|e| DockerError::RejectedPolicy(e.to_string()))?;
        let spec = validate_compose(tenant, yaml)?;

        let dir = base_dir
            .join("cpanelrust/compose")
            .join(tenant)
            .join(project_name);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("docker-compose.yml"), yaml.as_bytes())?;

        if dry_run {
            return Ok(spec
                .services
                .keys()
                .map(|s| format!("{tenant}_{project_name}_{s}"))
                .collect());
        }

        let docker = self.client()?;
        let mut deployed = Vec::new();
        for (svc_name, svc) in &spec.services {
            let cname = format!("cr_{tenant}_{project_name}_{svc_name}");
            let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
            for p in &svc.ports {
                let (hp, cp, proto) = validate_port_mapping(p)
                    .map_err(|e| DockerError::RejectedPolicy(e.to_string()))?;
                port_bindings.insert(
                    format!("{cp}/{proto}"),
                    Some(vec![PortBinding {
                        host_ip: Some("127.0.0.1".into()),
                        host_port: Some(hp.to_string()),
                    }]),
                );
            }
            let mut labels = HashMap::new();
            labels.insert("cpanelrust.managed".into(), "true".into());
            labels.insert("cpanelrust.tenant".into(), tenant.into());
            labels.insert("cpanelrust.project".into(), project_name.into());

            let cfg = Config {
                image: Some(svc.image.clone()),
                labels: Some(labels),
                host_config: Some(HostConfig {
                    privileged: Some(false),
                    memory: Some(512 * 1024 * 1024),
                    port_bindings: (!port_bindings.is_empty()).then_some(port_bindings),
                    ..Default::default()
                }),
                ..Default::default()
            };
            if docker.inspect_image(&svc.image).await.is_err() {
                let mut stream = docker.create_image(
                    Some(CreateImageOptions {
                        from_image: svc.image.as_str(),
                        ..Default::default()
                    }),
                    None,
                    None,
                );
                while let Some(_info) = stream.try_next().await.map_err(|e| {
                    DockerError::Daemon(format!("pull image {} gagal: {e}", svc.image))
                })? {}
            }
            let _ = docker
                .remove_container(
                    &cname,
                    Some(RemoveContainerOptions {
                        force: true,
                        ..Default::default()
                    }),
                )
                .await;
            let created = docker
                .create_container(
                    Some(CreateContainerOptions {
                        name: cname.as_str(),
                        platform: None,
                    }),
                    cfg,
                )
                .await
                .map_err(|e| DockerError::Daemon(e.to_string()))?;
            docker
                .start_container(&created.id, None::<StartContainerOptions<String>>)
                .await
                .map_err(|e| DockerError::Daemon(e.to_string()))?;
            deployed.push(created.id);
        }
        Ok(deployed)
    }

    pub async fn container_action(
        &self,
        container_id: &str,
        action: &str,
        tenant_filter: Option<&str>,
    ) -> Result<(), DockerError> {
        validate_container_action(action)
            .map_err(|e| DockerError::RejectedPolicy(e.to_string()))?;
        let docker = self.client()?;
        let info = docker
            .inspect_container(container_id, None)
            .await
            .map_err(|e| DockerError::Daemon(e.to_string()))?;
        let labels = info.config.and_then(|c| c.labels).unwrap_or_default();
        if labels.get("cpanelrust.managed").map(String::as_str) != Some("true") {
            return Err(DockerError::RejectedPolicy(
                "kontainer bukan milik CPanelRust".into(),
            ));
        }
        if let Some(tf) = tenant_filter {
            if labels.get("cpanelrust.tenant").map(String::as_str) != Some(tf) {
                return Err(DockerError::RejectedPolicy(
                    "akses lintas tenant ditolak".into(),
                ));
            }
        }
        match action {
            "start" => {
                docker
                    .start_container(container_id, None::<StartContainerOptions<String>>)
                    .await
            }
            "stop" => {
                docker
                    .stop_container(container_id, None::<StopContainerOptions>)
                    .await
            }
            "restart" => {
                docker
                    .restart_container(container_id, None::<RestartContainerOptions>)
                    .await
            }
            "remove" => {
                docker
                    .remove_container(
                        container_id,
                        Some(RemoveContainerOptions {
                            force: true,
                            ..Default::default()
                        }),
                    )
                    .await
            }
            _ => unreachable!(),
        }
        .map_err(|e| DockerError::Daemon(e.to_string()))?;
        Ok(())
    }
}
