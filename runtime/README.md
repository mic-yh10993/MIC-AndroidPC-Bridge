# mic-androidpc-runtime

这是 MIC-AndroidPC-Bridge 的自有运行时控制平面。它不调用 Waydroid，也不假设已有 Android 容器。

## 构建

```bash
cargo test --manifest-path runtime/Cargo.toml
cargo build --release --manifest-path runtime/Cargo.toml
```

## 使用

启动 Unix socket 服务：

```bash
mic-androidpc-runtime serve
```

控制应用实例：

```bash
mic-androidpc-runtime launch --package com.example.editor
mic-androidpc-runtime open --package com.example.editor --uri file:///shared/report.txt
mic-androidpc-runtime status
mic-androidpc-runtime stop --package com.example.editor
```

socket 路径可通过 `MIC_ANDROIDPC_RUNTIME_SOCKET` 或 `--socket PATH` 指定。

当前模块负责协议、状态和生命周期控制。下一层会接入自有 Android guest 启动器、共享目录映射、Wayland toplevel 和 GPU backend。保持这些能力分层后，guest 可以使用定制 LineageOS system image，而桌面协议不需要改动。
