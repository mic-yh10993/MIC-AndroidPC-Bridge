# ArcBridgeIme

这是可以放入 AOSP 或 LineageOS 产品树的代理输入法模块。它实现 `android.inputmethodservice.InputMethodService`，通过 Android abstract LocalSocket `arcbridge-ime` 接收桌面侧的 JSON-lines 消息。

支持的消息与桌面端 `arcbridge.ime` 对齐：

- `commit_text`：调用当前 `InputConnection.commitText()`。
- `key_event`：把未被宿主输入法消费的按键转换成 Android `KeyEvent`。
- `focus_changed` 和 `cursor_rect`：由协议保留，后续用于候选框定位和焦点同步。

## 放入产品树

把 `android/ArcBridgeIme` 复制到产品源码树，例如 `packages/apps/ArcBridgeIme`，并在产品 makefile 中加入：

```make
PRODUCT_PACKAGES += ArcBridgeIme
```

使用 Soong 构建：

```bash
m ArcBridgeIme
```

模块使用 platform certificate 和 `privileged: true`，因为它需要作为系统 IME 安装。生产镜像还需要在默认输入法配置中加入 `org.arcbridge.ime/.ArcBridgeInputMethodService`，并由桌面侧运行时负责建立对应的 LocalSocket 转发。

这个模块不修改 Android framework，也不假设 Waydroid 的具体镜像路径。它是 ROM 集成层的最小实现，方便在 LineageOS、定制 Waydroid system image 或其他 AOSP 产品中复用。
