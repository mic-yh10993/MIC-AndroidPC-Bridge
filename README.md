# MIC-AndroidPC-Bridge

`MIC-AndroidPC-Bridge` 是一个面向 Linux 桌面的 Android 应用集成项目。正式目标是自研 Android 运行时、窗口桥接、文件桥接和输入法桥接，不把 Waydroid、Anbox 或其他 Android 容器作为运行依赖。

当前仓库包含桌面集成层、Rust runtime、官方 AVD/AOSP x86_64 QEMU/KVM backend、AOSP/LineageOS 代理输入法模块和 ROM 外部组件 staging。QEMU 启动计划、进程启动和 ADB boot health 已实现。真实 Android image boot 仍需要带 `/dev/kvm` 的 Linux 主机和官方 Android package。

完整实现状态、未实现边界、验证结果和交接步骤见 [HANDOFF.md](HANDOFF.md)。

## 当前状态

已实现：

- Linux `launch/open/drop/register/unregister/doctor/settings` 桌面桥。
- Rust Unix socket JSON-lines runtime 控制平面。
- AVD/AOSP 镜像发现和完整启动文件校验。
- QEMU/KVM 启动计划、data/shared 目录接线和 ADB 5555 转发。
- `avd-start --wait-for-boot` 的 `adb` 与 `sys.boot_completed` 检查。
- GApps 设置、外部 GApps/ARM staging 和 manifest 校验。
- Python、Rust、ROM contract 和 fake AVD GitHub Actions 验证。

未实现：

- 在当前 Sandbox 中实际启动 Android image。Sandbox 没有 QEMU 和 `/dev/kvm`。
- Android ActivityManager 真实应用启动和安装。
- Wayland surface、GPU、真实窗口、剪贴板和拖放通道。
- Android guest 内 `micshared` 的实际挂载。
- 真实 ROM 中 IME、ARM 应用和 GApps 的端到端验证。

## 当前架构

```text
Linux 桌面
├── mic-androidpc-bridge
├── MIME .desktop handler
├── SharedFiles 共享文件层
├── mic-androidpc-runtime 命令协议
├── JSON-lines 输入法协议
├── Wayland data-device 接收器（未实现）
          │
          ├── Unix socket
          ├── 共享目录协议
          └── 自有 Android 运行时
                    │
                    └── AOSP/LineageOS MicAndroidIme
```

桌面侧只依赖 `mic-androidpc-runtime` 这个自有协议。当前运行时路线使用官方 Android AVD/AOSP x86_64 system image 和自有 QEMU/KVM backend。项目不会调用 `waydroid` 命令。

## 开发和测试

```bash
python3 -m venv .venv
. .venv/bin/activate
pip install -e .
PYTHONPATH=src python -m unittest discover -s tests -v
```

测试只依赖 Python 标准库。GitHub Actions 会在 Python 3.11 和 3.12 上重复编译、测试、检查 CLI 和检查 Android ROM 模块。

## 当前命令

启动 Android 应用：

```bash
mic-androidpc-bridge launch com.example.editor
```

复制文件到自有运行时共享目录，并请求指定应用打开：

```bash
mic-androidpc-bridge open com.example.editor ~/文档/报告.txt
```

注册 MIME handler：

```bash
mic-androidpc-bridge register com.example.editor \
  --name "Android Editor" \
  --mime text/plain \
  --mime text/markdown
```

批量接收文件：

```bash
mic-androidpc-bridge drop com.example.viewer ~/下载/a.pdf ~/下载/b.pdf
printf '%s\n' ~/下载/a.pdf | mic-androidpc-bridge drop com.example.viewer --stdin
```

在没有自有运行时的环境中只验证文件复制和 URI：

```bash
printf '%s\n' ~/下载/a.pdf | \
  mic-androidpc-bridge drop com.example.viewer --stdin --dry-run
```

检查宿主机：

```bash
mic-androidpc-bridge doctor
mic-androidpc-bridge doctor --status
```

GApps 默认关闭。软件设置可以切换开关：

```bash
mic-androidpc-bridge settings gapps status
mic-androidpc-bridge settings gapps on
mic-androidpc-bridge settings gapps off
```

开关写入 `~/.config/MIC-AndroidPC-Bridge/settings.json`。ROM 构建默认使用最小 profile；只有设置 `MIC_ENABLE_GAPPS=1` 并提供构建者有权使用的 `vendor/mic/gapps/gapps.mk` 时，才会纳入 GApps profile。

共享目录默认是 `~/.local/share/MIC-AndroidPC-Bridge/Host`。可以通过 `--shared-dir` 或 `ARCBRIDGE_SHARED_DIR` 修改。该目录由未来的自有运行时映射到 Android 文件空间。

## Android 代理 IME

AOSP/LineageOS 模块位于 `android/MicAndroidIme`。它实现 Android `InputMethodService`，通过 abstract LocalSocket `mic-androidpc-ime` 接收桌面侧 JSON-lines 消息。

复制到 AOSP/LineageOS 产品树后，在产品配置中加入：

```make
PRODUCT_PACKAGES += MicAndroidIme
```

然后构建：

```bash
m MicAndroidIme
```

协议支持 `commit_text`、`key_event`、`focus_changed` 和 `cursor_rect`。目前 Android 侧已经实现文本提交和按键事件，候选框定位和真实 ROM 构建验证还在后续阶段。

## 明确不依赖 Waydroid

项目代码、CLI 和 CI 不调用 `waydroid`。以前版本中的 Waydroid 适配器已经移除。后续自有运行时需要自行负责 Android 生命周期、应用启动、窗口 surface、GPU、文件共享、权限和进程隔离。
