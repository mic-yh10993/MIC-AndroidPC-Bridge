use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

#[derive(Debug, Clone)]
pub struct GuestConfig {
    pub backend: String,
    pub executable: PathBuf,
    pub system_image: PathBuf,
    pub data_dir: PathBuf,
    pub shared_dir: PathBuf,
    pub components_dir: Option<PathBuf>,
    pub memory_mb: u32,
    pub cpus: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuestLaunchPlan {
    pub executable: PathBuf,
    pub args: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ComponentsManifest {
    gapps_profile: bool,
    arm64_translation: bool,
    arm32_houdini: bool,
}

impl GuestConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.backend.is_empty() {
            return Err("guest backend must not be empty".into());
        }
        if !self.system_image.is_file() {
            return Err(format!(
                "system image does not exist: {}",
                self.system_image.display()
            ));
        }
        if let Some(components_dir) = &self.components_dir {
            if !components_dir.is_dir() {
                return Err(format!(
                    "guest components directory does not exist: {}",
                    components_dir.display()
                ));
            }
            validate_components(components_dir)?;
        }
        if self.memory_mb < 1024 {
            return Err("guest memory must be at least 1024 MiB".into());
        }
        if self.cpus == 0 {
            return Err("guest CPU count must be greater than zero".into());
        }
        Ok(())
    }

    pub fn prepare(&self) -> Result<(), String> {
        self.validate()?;
        fs::create_dir_all(&self.data_dir).map_err(|e| format!("create data dir: {e}"))?;
        fs::create_dir_all(&self.shared_dir).map_err(|e| format!("create shared dir: {e}"))?;
        Ok(())
    }

    pub fn plan(&self) -> Result<GuestLaunchPlan, String> {
        self.validate()?;
        let mut args = vec![
            "--backend".into(),
            self.backend.clone(),
            "--system-image".into(),
            self.system_image.display().to_string(),
            "--data-dir".into(),
            self.data_dir.display().to_string(),
            "--shared-dir".into(),
            self.shared_dir.display().to_string(),
            "--memory-mb".into(),
            self.memory_mb.to_string(),
            "--cpus".into(),
            self.cpus.to_string(),
        ];
        if let Some(components_dir) = &self.components_dir {
            args.extend([
                "--components-dir".into(),
                components_dir.display().to_string(),
            ]);
        }
        Ok(GuestLaunchPlan {
            executable: self.executable.clone(),
            args,
        })
    }
}

fn validate_components(components_dir: &Path) -> Result<(), String> {
    let manifest_path = components_dir.join("manifest.json");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("read components manifest {}: {e}", manifest_path.display()))?;
    let manifest: ComponentsManifest =
        serde_json::from_str(&manifest).map_err(|e| format!("parse components manifest: {e}"))?;
    if manifest.gapps_profile && !components_dir.join("gapps/gapps.mk").is_file() {
        return Err("components manifest enables GApps but gapps/gapps.mk is missing".into());
    }
    if manifest.arm64_translation
        && !components_dir
            .join("arm_translation/lib64/libndk_translation.so")
            .is_file()
    {
        return Err(
            "components manifest enables ARM64 translation but the library is missing".into(),
        );
    }
    if manifest.arm32_houdini
        && !components_dir
            .join("arm_translation/lib/libhoudini.so")
            .is_file()
    {
        return Err("components manifest enables ARM32 Houdini but the library is missing".into());
    }
    Ok(())
}

pub struct GuestProcess {
    child: Child,
}

impl GuestProcess {
    pub fn spawn(config: &GuestConfig) -> Result<Self, String> {
        config.prepare()?;
        let plan = config.plan()?;
        let child = Command::new(&plan.executable)
            .args(&plan.args)
            .spawn()
            .map_err(|e| format!("spawn guest backend: {e}"))?;
        Ok(Self { child })
    }

    pub fn is_running(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|e| format!("inspect guest process: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tempdir() -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("mic-guest-test-{suffix}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn config(root: &Path) -> GuestConfig {
        let image = root.join("system.img");
        File::create(&image).unwrap();
        GuestConfig {
            backend: "test-backend".into(),
            executable: PathBuf::from("/bin/true"),
            system_image: image,
            data_dir: root.join("data"),
            shared_dir: root.join("shared"),
            components_dir: None,
            memory_mb: 2048,
            cpus: 2,
        }
    }

    #[test]
    fn plan_contains_only_explicit_guest_inputs() {
        let root = tempdir();
        let plan = config(&root).plan().unwrap();
        assert_eq!(plan.executable, PathBuf::from("/bin/true"));
        assert!(plan.args.iter().any(|arg| arg.ends_with("system.img")));
        assert!(plan.args.iter().any(|arg| arg == "test-backend"));
    }

    #[test]
    fn plan_forwards_validated_components_directory() {
        let root = tempdir();
        let components = root.join("components");
        fs::create_dir_all(&components).unwrap();
        fs::write(
            components.join("manifest.json"),
            r#"{"gapps_profile":false,"arm64_translation":false,"arm32_houdini":false}"#,
        )
        .unwrap();
        let mut guest = config(&root);
        guest.components_dir = Some(components.clone());
        let plan = guest.plan().unwrap();
        assert!(plan.args.iter().any(|arg| arg == "--components-dir"));
        assert!(plan
            .args
            .iter()
            .any(|arg| arg == &components.display().to_string()));
    }

    #[test]
    fn prepare_creates_runtime_directories() {
        let root = tempdir();
        let guest = config(&root);
        guest.prepare().unwrap();
        assert!(guest.data_dir.is_dir());
        assert!(guest.shared_dir.is_dir());
    }

    #[test]
    fn missing_image_is_rejected() {
        let root = tempdir();
        let mut guest = config(&root);
        guest.system_image = root.join("missing.img");
        assert!(guest.validate().is_err());
    }
}
