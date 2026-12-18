# arc-bridge

`arc-bridge` 是 Linux 桌面与 Android 运行时之间的编排层。第一阶段不修改 Waydroid 或 Android 镜像，先把文件打开流程做成可测试的独立模块。

## 当前已实现

- `WaydroidRuntime`：把运行时命令隔离在一个适配器中。
- `SharedFiles`：将宿主机文件复制到 Android 可见的共享目录。
- `Bridge.open_file()`：复制文件、生成 `file://` URI，再发送 Android `VIEW` intent。
- CLI：支持启动包和“用指定包打开文件”。
- mock 运行时单元测试：不需要安装 Waydroid，也不需要图形桌面。

## 本地开发

```bash
python3 -m venv .venv
. .venv/bin/activate
pip install -e . pytest
pytest -q
```

## 使用

```bash
# 直接启动应用
arcbridge launch com.example.editor

# 复制文件到共享目录，并请求 Android 应用打开它
arcbridge open com.example.editor ~/文档/报告.txt
```

共享目录默认是 `~/.local/share/arc-bridge/Host`。可以通过 `--shared-dir` 或 `ARCBRIDGE_SHARED_DIR` 修改。当前目录需要由 Waydroid 映射到 Android 的 `Download/Host` 或等价位置。

## 阶段边界

这一阶段只负责“文件到达 + 应用唤起”。它还没有声称实现真实跨窗口拖放、宿主输入法直通或任意 Android 应用的兼容性。后续阶段会分别加入 `.desktop` MIME 注册、拖放接收器，以及运行时能力探测。
