# arc-bridge

`arc-bridge` 是 Linux 桌面与 Android 运行时之间的编排层。项目先把宿主桌面集成做成可测试模块，再逐步接入 Waydroid 定制镜像。

## 当前已实现

第一阶段实现了 `WaydroidRuntime`、共享文件复制、Android `VIEW` intent 和 CLI 文件打开流程。

第二阶段增加了标准 freedesktop MIME handler。它会生成 `.desktop` 文件，让 Linux 文件管理器把指定 MIME 类型的文件交给指定 Android 包处理。

## 开发和测试

```bash
python3 -m venv .venv
. .venv/bin/activate
pip install -e .
PYTHONPATH=src python -m unittest discover -s tests -v
```

测试只依赖 Python 标准库。GitHub Actions 会在 Python 3.11 和 3.12 上重复编译、测试和 CLI 检查。

## 使用

直接启动 Android 应用：

```bash
arcbridge launch com.example.editor
```

复制文件到共享目录，并请求 Android 应用打开它：

```bash
arcbridge open com.example.editor ~/文档/报告.txt
```

注册 MIME handler：

```bash
arcbridge register com.example.editor \
  --name "Android Editor" \
  --mime text/plain \
  --mime text/markdown
```

默认文件会写入 `~/.local/share/applications/arcbridge-com.example.editor.desktop`。注销时使用：

```bash
arcbridge unregister com.example.editor
```

检查宿主机是否具备运行条件：

```bash
arcbridge doctor
arcbridge doctor --status
```

诊断命令输出 JSON。缺少 Waydroid 或不可写目录时返回非零退出码。Wayland 会话和 `update-desktop-database` 只作为可选检查。

文件管理器的拖放代理可以直接传入文件，也可以从标准输入读取路径：

```bash
arcbridge drop com.example.viewer ~/下载/a.pdf ~/下载/b.pdf
printf '%s\n' ~/下载/a.pdf | arcbridge drop com.example.viewer --stdin
```

没有 Android 运行时时，可以用 `--dry-run` 只验证复制和 URI 生成：

```bash
printf '%s\n' ~/下载/a.pdf | arcbridge drop com.example.viewer --stdin --dry-run
```

共享目录默认是 `~/.local/share/arc-bridge/Host`。可以通过全局参数 `--shared-dir` 或环境变量 `ARCBRIDGE_SHARED_DIR` 修改。该目录需要由 Waydroid 映射到 Android 的 `Download/Host` 或等价位置。

## 当前阶段

当前阶段已经加入 Waydroid 能力探测和共享目录检查。接下来接入定制 ROM：预置代理 IME、声明共享目录权限，并为宿主 `text-input-v3` 桥接保留独立接口。桌面侧代码不会绑定某个 Android 镜像，方便后续切换到定制 LineageOS 或其他运行时。

输入法桥接的第一版协议位于 `arcbridge.ime`。它使用版本化 JSON-lines 消息，支持 `commit_text`、`key_event`、`focus_changed` 和 `cursor_rect`。定制 ROM 的代理 IME 可以把这些消息映射到 Android `InputConnection`，桌面端通过 Unix socket 发送。

Android 侧代理 IME 已放在 `android/ArcBridgeIme`。它是一个 AOSP Soong 模块，使用 `InputMethodService` 和 abstract LocalSocket `arcbridge-ime` 接收协议消息。复制到 AOSP/LineageOS 产品树后，可通过 `PRODUCT_PACKAGES += ArcBridgeIme` 和 `m ArcBridgeIme` 构建。
