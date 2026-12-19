use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvdImages {
    pub package_dir: PathBuf,
    pub system: PathBuf,
    pub vendor: Option<PathBuf>,
    pub ramdisk: Option<PathBuf>,
    pub kernel: Option<PathBuf>,
    pub userdata: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QemuPlan {
    pub executable: PathBuf,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvdPlan {
    pub images: AvdImages,
    pub qemu: QemuPlan,
}

impl AvdImages {
    pub fn discover(package_dir: &Path) -> Result<Self, String> {
        if !package_dir.is_dir() {
            return Err(format!(
                "AVD package directory does not exist: {}",
                package_dir.display()
            ));
        }
        let system = first_file(package_dir, &["system.img", "system-qemu.img"])
            .ok_or_else(|| "AVD package has no system.img or system-qemu.img".to_string())?;
        let vendor = first_file(package_dir, &["vendor.img", "vendor-qemu.img"])
            .ok_or_else(|| "AVD package has no vendor.img or vendor-qemu.img".to_string())?;
        let ramdisk = first_file(package_dir, &["ramdisk.img"])
            .ok_or_else(|| "AVD package has no ramdisk.img".to_string())?;
        let kernel = first_file(package_dir, &["kernel-ranchu-64", "kernel-ranchu"])
            .ok_or_else(|| "AVD package has no kernel-ranchu-64 or kernel-ranchu".to_string())?;
        Ok(Self {
            package_dir: package_dir.to_path_buf(),
            system,
            vendor: Some(vendor),
            ramdisk: Some(ramdisk),
            kernel: Some(kernel),
            userdata: first_file(package_dir, &["userdata.img"]),
        })
    }

    pub fn qemu_plan(
        &self,
        executable: impl Into<PathBuf>,
        memory_mb: u32,
        cpus: u32,
    ) -> Result<QemuPlan, String> {
        if memory_mb < 1024 || cpus == 0 {
            return Err("QEMU guest memory/CPU values are invalid".into());
        }
        let mut args = vec![
            "-machine".into(),
            "q35,accel=kvm".into(),
            "-cpu".into(),
            "host".into(),
            "-m".into(),
            memory_mb.to_string(),
            "-smp".into(),
            cpus.to_string(),
            "-nographic".into(),
            "-netdev".into(),
            "user,id=micnet,hostfwd=tcp::5555-:5555".into(),
            "-device".into(),
            "virtio-net-pci,netdev=micnet".into(),
        ];
        if let Some(kernel) = &self.kernel {
            args.extend(["-kernel".into(), kernel.display().to_string()]);
        }
        if let Some(ramdisk) = &self.ramdisk {
            args.extend(["-initrd".into(), ramdisk.display().to_string()]);
        }
        args.extend([
            "-append".into(),
            "console=ttyS0 androidboot.hardware=ranchu".into(),
            "-drive".into(),
            format!(
                "if=none,file={},format=raw,readonly=on,id=system",
                self.system.display()
            ),
            "-device".into(),
            "virtio-blk-pci,drive=system".into(),
        ]);
        add_drive(&mut args, "vendor", self.vendor.as_ref(), true);
        add_drive(&mut args, "userdata", self.userdata.as_ref(), false);
        Ok(QemuPlan {
            executable: executable.into(),
            args,
        })
    }

    pub fn plan(
        &self,
        executable: impl Into<PathBuf>,
        memory_mb: u32,
        cpus: u32,
    ) -> Result<AvdPlan, String> {
        Ok(AvdPlan {
            images: self.clone(),
            qemu: self.qemu_plan(executable, memory_mb, cpus)?,
        })
    }

    pub fn plan_with_runtime(
        &self,
        executable: impl Into<PathBuf>,
        memory_mb: u32,
        cpus: u32,
        data_dir: &Path,
        shared_dir: &Path,
    ) -> Result<AvdPlan, String> {
        if !data_dir.is_dir() {
            return Err(format!(
                "AVD data directory does not exist: {}",
                data_dir.display()
            ));
        }
        if !shared_dir.is_dir() {
            return Err(format!(
                "AVD shared directory does not exist: {}",
                shared_dir.display()
            ));
        }
        let mut qemu = self.qemu_plan(executable, memory_mb, cpus)?;
        let data_image = data_dir.join("userdata.img");
        if data_image.is_file() {
            add_drive(&mut qemu.args, "data", Some(&data_image), false);
        }
        qemu.args.extend([
            "-virtfs".into(),
            format!(
                "local,path={},mount_tag=micshared,security_model=none,id=micshared",
                shared_dir.display()
            ),
        ]);
        Ok(AvdPlan {
            images: self.clone(),
            qemu,
        })
    }
}

pub fn spawn_qemu(plan: &QemuPlan) -> Result<Child, String> {
    if !plan.executable.is_file() {
        return Err(format!(
            "QEMU executable does not exist or is not a file: {}",
            plan.executable.display()
        ));
    }
    if !Path::new("/dev/kvm").exists() {
        return Err(
            "KVM is unavailable: /dev/kvm is missing; refusing to claim a real Android boot".into(),
        );
    }
    Command::new(&plan.executable)
        .args(&plan.args)
        .spawn()
        .map_err(|error| format!("spawn QEMU/KVM guest: {error}"))
}

pub fn wait_for_boot(adb: &Path, serial: &str, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if Instant::now() >= deadline {
            return Err(format!(
                "Android boot did not reach sys.boot_completed=1 within {} seconds",
                timeout.as_secs()
            ));
        }
        let state = Command::new(adb)
            .args(["-s", serial, "get-state"])
            .output()
            .map_err(|error| format!("run adb get-state: {error}"))?;
        if state.status.success() && String::from_utf8_lossy(&state.stdout).trim() == "device" {
            let boot = Command::new(adb)
                .args(["-s", serial, "shell", "getprop", "sys.boot_completed"])
                .output()
                .map_err(|error| format!("run adb boot probe: {error}"))?;
            if boot.status.success() && String::from_utf8_lossy(&boot.stdout).trim() == "1" {
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn first_file(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

fn add_drive(args: &mut Vec<String>, id: &str, path: Option<&PathBuf>, readonly: bool) {
    if let Some(path) = path {
        let mut drive = format!("if=none,file={},format=raw", path.display());
        if readonly {
            drive.push_str(",readonly=on");
        }
        drive.push_str(&format!(",id={id}"));
        args.extend([
            "-drive".into(),
            drive,
            "-device".into(),
            format!("virtio-blk-pci,drive={id}"),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tempdir() -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("mic-avd-test-{suffix}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn discovers_avd_images_and_builds_qemu_plan() {
        let dir = tempdir();
        fs::write(dir.join("system.img"), b"system").unwrap();
        fs::write(dir.join("vendor.img"), b"vendor").unwrap();
        fs::write(dir.join("ramdisk.img"), b"ramdisk").unwrap();
        fs::write(dir.join("kernel-ranchu-64"), b"kernel").unwrap();
        let images = AvdImages::discover(&dir).unwrap();
        let plan = images
            .qemu_plan("/usr/bin/qemu-system-x86_64", 2048, 2)
            .unwrap();
        assert_eq!(
            plan.executable,
            PathBuf::from("/usr/bin/qemu-system-x86_64")
        );
        assert!(plan.args.iter().any(|arg| arg == "-kernel"));
        assert!(plan.args.iter().any(|arg| arg.contains("id=system")));
        assert!(plan.args.iter().any(|arg| arg.contains("id=vendor")));
    }

    #[test]
    fn missing_system_image_is_rejected() {
        let dir = tempdir();
        assert!(AvdImages::discover(&dir).is_err());
    }
}
