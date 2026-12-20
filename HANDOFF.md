# MIC-AndroidPC-Bridge 技术交接文档

更新时间：2026-12-20

仓库：`https://github.com/mic-yh10993/MIC-AndroidPC-Bridge.git`

当前分支：`master`

最新代码提交：`e542f8e`（已推送到远程）

## 1. 项目目标

MIC-AndroidPC-Bridge 的目标是在 Linux 桌面上集成 Android 应用。项目自行实现桌面桥接、Android guest 生命周期、窗口和文件集成，不依赖 Waydroid、Anbox 或其他 Android 容器产品。

Android 底座路线已经确定为官方 Android AOSP/AVD x86_64 预编译 system image。LineageOS 只作为外部 GApps、ARM 兼容组件和 Android 模块的来源。外部组件不会被仓库伪装成官方 LineageOS 内容。

最终产品需要具备以下能力：

- 在 Linux 上启动真实 Android guest。
- 启动 Android 应用并追踪应用状态。
- 把 Android 窗口接入 Linux 桌面。
- 实现剪贴板、文件拖放和共享目录。
- 实现桌面输入法与 Android IME 通信。
- 可选启用 GApps。
- 支持 ARM Android 应用。
- 使用 GitHub Actions 持续验证代码和构建入口。

## 2. 当前架构

```text
Linux desktop
  │
  ├── Python mic-androidpc-bridge CLI
  │     ├── launch/open/drop
  │     ├── MIME .desktop handler
  │     ├── SharedFiles 复制和 URI 生成
  │     └── GApps 设置持久化
  │
  ├── Rust mic-androidpc-runtime
  │     ├── Unix socket JSON-lines 控制平面
  │     ├── DesktopEvent 模型和校验
  │     ├── guest-plan
  │     ├── AVD 镜像发现
  │     ├── QEMU/KVM 启动计划
  │     ├── QEMU 进程启动
  │     └── ADB boot health check
  │
  ├── Android MicAndroidIme
  │     └── abstract LocalSocket JSON-lines IME 协议
  │
  └── 官方 Android AVD/AOSP x86_64 image
        ├── system image
        ├── vendor image
        ├── ramdisk
        ├── kernel-ranchu(-64)
        └── 可选 userdata image
```

## 3. 已实现功能

### 3.1 Linux 桌面桥

Python CLI 位于 `src/micbridge`，已经实现：

- `launch`：请求运行时启动 Android 包。
- `open`：复制宿主文件到共享目录，并生成 `file://` URI。
- `drop`：批量文件拖放、stdin 输入和 dry-run。
- `register` / `unregister`：生成和管理 MIME `.desktop` handler。
- `doctor`：检查宿主配置和运行时连接状态（新增可选 KVM/QEMU/adb 环境就绪检查）。
- `settings gapps on|off|status`：持久化 GApps 开关，运行时启动自动同步。
- `avd-plan`：生成 QEMU/KVM 启动计划，不启动 guest（需 `--avd-package-dir` 或 `--package-dir`）。
- `list-packages`：通过 ADB 列出 guest 已安装包（需真实 guest 运行）。
- `start <package> <activity>`：通过 ADB 启动 Android Activity（需真实 guest 运行）。
- `install <apk>`：通过 ADB 安装 APK（需真实 guest 运行）。
- `uninstall <package>`：通过 ADB 卸载包（需真实 guest 运行）。
- 同名文件保护、MIME 类型识别、URI 校验和批量投递。
- 新增 `micbridge.desktop_event` 模块：Wayland 窗口桥 Python 客户端，支持 create_surface/configure_surface/close_surface/clipboard_offer/clipboard_data/drop_files。

默认共享目录是：

```text
~/.local/share/MIC-AndroidPC-Bridge/Host
```

### 3.2 Rust runtime 控制平面

Rust crate 位于 `runtime/`，已经实现：

- Unix socket JSON-lines 服务。
- `serve`、`launch`、`open`、`stop`、`status`、`configure`。
- `avd-plan`、`avd-start`（含 `--dry-run`）。
- 应用状态追踪和 GApps 状态追踪（持久化到 `~/.config/MIC-AndroidPC-Bridge/settings.json`，启动自动同步）。
- DesktopEvent 模型，包括窗口创建、缩放、关闭、剪贴板和文件拖放。
- 文件 URI、MIME、窗口尺寸和应用 ID 校验。
- guest 配置目录创建和启动计划生成。
- components manifest 校验。
- **新增**：`SurfaceManager` 多 Wayland surface 管理器，支持表面创建、焦点追踪、按 app_id 查找、关闭清理。
- **新增**：`Request::Desktop` 事件路由到 `SurfaceManager.handle_event()`。

当前 runtime 的应用 `launch` 仍然是状态控制面操作。它还没有连接 Android ActivityManager。

### 3.3 官方 AVD/AOSP guest backend

`runtime/src/avd.rs` 已实现：

- 从官方 AVD/AOSP package directory 发现镜像。
- 强制校验以下启动文件：
  - `system.img` 或 `system-qemu.img`。
  - `vendor.img` 或 `vendor-qemu.img`。
  - `ramdisk.img`。
  - `kernel-ranchu-64` 或 `kernel-ranchu`。
- 可选发现 `userdata.img`。
- 生成 QEMU x86_64/KVM 参数。
- 使用 `q35,accel=kvm`、`-cpu host` 和 virtio block device。
- 把 `data-dir/userdata.img` 作为 data 盘接入。
- 使用 QEMU `virtfs` 暴露宿主 `shared-dir`，mount tag 为 `micshared`。
- 使用 user-mode networking 把宿主 `127.0.0.1:5555` 转发到 guest `5555`。
- 检查 `/dev/kvm` 和 QEMU executable。
- 缺少 QEMU 或 KVM 时返回明确错误。
- 通过 ADB 检查 `get-state` 和 `sys.boot_completed=1`。
- boot health 超时会终止 QEMU 子进程。

当前 CLI：

```bash
# 只生成启动计划
runtime/target/release/mic-androidpc-runtime avd-plan \
  --package-dir /path/to/android-avd-package \
  --qemu /usr/bin/qemu-system-x86_64 \
  --data-dir /path/to/data \
  --shared-dir /path/to/shared \
  --memory-mb 4096 \
  --cpus 4

# dry-run，不启动 guest
runtime/target/release/mic-androidpc-runtime avd-start \
  --package-dir /path/to/android-avd-package \
  --qemu /usr/bin/qemu-system-x86_64 \
  --data-dir /path/to/data \
  --shared-dir /path/to/shared \
  --memory-mb 4096 \
  --cpus 4 \
  --dry-run

# 在具备 QEMU/KVM 和 adb 的机器上启动并等待 Android 完成启动
runtime/target/release/mic-androidpc-runtime avd-start \
  --package-dir /path/to/android-avd-package \
  --qemu /usr/bin/qemu-system-x86_64 \
  --data-dir /path/to/data \
  --shared-dir /path/to/shared \
  --memory-mb 4096 \
  --cpus 4 \
  --wait-for-boot \
  --adb adb \
  --serial 127.0.0.1:5555 \
  --timeout-sec 180
```

### 3.4 Android IME

Android 模块位于 `android/MicAndroidIme`，已经实现：

- `InputMethodService` 原型。
- abstract LocalSocket `mic-androidpc-ime`。
- JSON-lines 消息接收。
- `commit_text`。
- `key_event`。
- `focus_changed` 和 `cursor_rect` 消息入口。

真实 ROM 安装、真实输入法注册和真实 Android guest 内运行仍未完成。

### 3.5 ROM 和外部组件

`rom/` 已实现：

- LineageOS manifest 和 minimal profile。
- 官方 Android prebuilt 目录校验。
- `system.img` / `system-qemu.img` 发现。
- `vendor.img`、`ramdisk.img`、`kernel-ranchu(-64)` 列举。
- 外部 Lineage GApps staging。
- ARM64 `libndk_translation` staging。
- 可选授权 ARM32 Houdini 输入。
- `manifest.json` 组件一致性校验。
- `MIC_SKIP_SYNC=1` 增量模式。
- `MIC_PREBUILT_SYSTEM_IMAGE` 预编译镜像复用。
- `MIC_PREBUILT_ANDROID_DIR` 官方 Android 包复用。
- `MIC_LINEAGE_COMPONENTS_DIR` 外部组件 staging。
- GitHub Actions ROM workflow 的 runner、预编译和增量输入参数。

完整 LineageOS 从零构建仍受 GitHub 标准 runner 磁盘空间限制。仓库已经保留预编译 Android image 路线作为默认可行路线。

## 4. 尚未实现的功能

### 4.1 尚未完成真实 Android boot 验证

代码已经具备 QEMU/KVM 启动入口、ADB 转发和 boot health 检查。当前 Sandbox 没有 `/dev/kvm`、QEMU 和真实官方 Android package，因此尚未取得真实 Android guest 的 `adb device` 和 `sys.boot_completed=1` 结果。

这一步必须在具备以下条件的机器上完成：

- Linux。
- QEMU x86_64。
- 可用 `/dev/kvm`。
- 官方 Android AVD/AOSP x86_64 package。
- 可访问的 `adb`。
- 具备 kernel、ramdisk、system 和 vendor 的完整镜像组合。

### 4.2 Android 应用真实启动尚未完成

Rust `launch` 目前只更新运行时状态。尚未实现：

- guest 内 Android `ActivityManager` 控制。
- 通过 ADB 或自有控制通道启动 package。
- package 安装、卸载和版本管理。
- 应用进程 PID 和崩溃状态追踪。

### 4.3 Wayland 窗口桥部分完成

已完成协议模型与校验层，以及 Rust 侧多 Surface 管理器：

- `DesktopEvent` 枚举（CreateSurface/ConfigureSurface/CloseSurface/ClipboardOffer/ClipboardData/DropFiles）+ `validate()` 校验。
- `SurfaceState` 生命周期状态机（Created/Configured/Visible/Focused/Blurred/Closed）与严格状态转移校验。
- `SurfaceManager` 多 surface 管理器：表面创建、焦点追踪、按 app_id 查找、关闭清理。
- `Request::Desktop` 事件路由到 `SurfaceManager.handle_event()`。
- Python `micbridge.desktop_event` 模块：create_surface/configure_surface/close_surface/clipboard_offer/clipboard_data/drop_files 客户端，Unix socket JSON-lines 通信。

尚未完成：

- 真实 Wayland surface 到 Linux 窗口的显示（需 Wayland 合成器集成）。
- Android surface 到 Linux 窗口的实际同步。
- 窗口移动、缩放和关闭的真实同步。
- GPU 加速和 buffer 导入。

### 4.4 共享目录 guest 侧挂载尚未完成

QEMU 已通过 `virtfs` 暴露 `micshared`。Android guest 内还需要：

- 确认 kernel 支持 9p/virtio 相关功能。
- 在 guest 启动阶段挂载 `micshared`。
- 把 Android 文件路径映射到宿主共享目录。
- 加入权限、UID/GID 和安全策略。

### 4.5 剪贴板和拖放真实通道尚未完成

协议模型和 URI 校验已经存在。尚未完成：

- Wayland data device 接收器。
- Android clipboard service 对接。
- Linux 与 Android MIME 数据双向同步。
- 真实窗口拖放事件传递。

### 4.6 IME 真实运行尚未完成

IME Java 原型已经存在。尚未完成：

- 真实 ROM 编译安装。
- 在 Android 设置中注册并启用 IME。
- LocalSocket 端到端运行验证。
- 候选框和光标位置真实同步。

### 4.7 ARM 应用兼容尚未完成真实验证

仓库已经提供 ARM64 `libndk_translation` 和可选 ARM32 Houdini staging 入口。尚未完成：

- 在真实 x86_64 Android guest 中加载 ARM64 翻译层。
- 安装 ARM APK。
- 启动 ARM 应用并验证 JNI、图形和文件访问。
- 形成可重复的 ARM compatibility smoke。

### 4.8 GApps 真实集成尚未完成

GApps 开关、外部组件 staging 和 manifest 校验已经完成。尚未完成：

- 将外部 GApps 正确集成到 Android system/vendor/product 分区。
- 启动真实 guest 并验证 Google Play Services。
- 验证设置中的 GApps 开关对 guest 配置的实际影响。

## 5. 当前验证结果

最新 CI：

```text
Run ID: 50492816858
结果：success
Python 3.11：success
Python 3.12：success
Rust tests：success
Runtime smoke：success
```

本地已验证：

- Python 单元测试 28 个全部通过（含 doctor 可选环境检查、avd-plan 委派、ADB 委派、IME focus/cursor 发送、桌面事件客户端）。
- Rust 单元测试（surface 状态机、多 surface 管理器、ID 不匹配拒绝等）。
- Rust 静态语法检查（括号/引号/方括号配对平衡，`cargo` 不在本地可用，CI 负责构建）。
- guest-plan。
- avd-plan。
- avd-start dry-run。
- fake AVD 关键文件校验。
- QEMU KVM 参数生成。
- `virtfs micshared` 参数生成。
- ADB 5555 转发参数生成。
- runtime Unix socket smoke。
- DesktopEvent smoke。

这些测试没有启动真实 Android image。

## 6. 交接后的推荐执行顺序

### 阶段一：真实 guest 启动

1. 准备带 KVM 的 Linux 主机。
2. 安装 QEMU x86_64 和 Android platform-tools。
3. 准备官方 AOSP/AVD x86_64 package。
4. 执行 `avd-plan`，检查所有路径。
5. 执行 `avd-start --wait-for-boot`。
6. 保存 QEMU 日志、ADB 状态和 `getprop` 输出。
7. 在 CI 或专用 runner 上增加真实启动验证标签。

### 阶段二：guest 共享目录

1. 确认 Android kernel 的 9p/virtio 支持。
2. 在 guest init 或启动脚本中挂载 `micshared`。
3. 从 Android shell 验证宿主文件可见。
4. 再接入 Python `open/drop` 流程。

### 阶段三：真实 Android 控制

1. 通过 ADB 实现 package 查询和 Activity 启动。
2. 将 Rust `launch/open/stop/status` 与真实 guest 状态绑定。
3. 增加 package 安装和错误反馈。

### 阶段四：窗口、输入和文件集成

1. 实现 Wayland surface 和 buffer 通路。
2. 实现剪贴板双向同步。
3. 实现真实拖放事件。
4. 编译并启用 Android IME。
5. 端到端验证文本输入。

### 阶段五：ARM 和 GApps

1. 在真实 guest 中部署 ARM64 translation。
2. 安装 ARM APK 并运行 smoke。
3. 部署外部 GApps。
4. 验证 GApps 开关和 Play Services。

## 7. 交接注意事项

- 不要把 `guest-plan`、`avd-plan`、`avd-start --dry-run` 或 fake AVD smoke 写成 Android 已启动。
- 只有真实拿到 ADB `device` 和 `sys.boot_completed=1`，才能记录真实 boot 完成。
- 不要把 Google Play、GApps 或 Houdini 二进制直接提交到仓库。
- 外部组件必须通过构建者提供的路径和授权输入进入 staging。
- 不要重新引入 Waydroid 作为运行依赖。
- GitHub 标准 runner 不适合完整 LineageOS 从零编译，优先使用官方预编译 Android image。
- 提交前运行 `git diff --check`、Rust tests、release build 和 `runtime/smoke.sh`。
