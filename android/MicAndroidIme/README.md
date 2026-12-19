# MicAndroidIme

这是可以放入 AOSP 或 LineageOS 产品树的代理输入法模块。它实现 `android.inputmethodservice.InputMethodService`，通过 Android abstract LocalSocket `mic-androidpc-ime` 接收桌面侧的 JSON-lines 消息。

支持的消息与桌面端 `micbridge.ime` 对齐：

- `commit_text`：调用当前 `InputConnection.commitText()`。
- `key_event`：把未被宿主输入法消费的按键转换成 Android `KeyEvent`。
- `focus_changed` 和 `cursor_rect`：由协议保留，后续用于候选框定位和焦点同步。

## 放入产品树

把 `android/MicAndroidIme` 复制到产品源码树，例如 `packages/apps/MicAndroidIme`，并在产品 makefile 中加入：

```make
PRODUCT_PACKAGES += MicAndroidIme
```

使用 Soong 构建：

```bash
m MicAndroidIme
```

模块使用 platform certificate 和 `privileged: true`，因为它需要作为系统 IME 安装。生产镜像还需要在默认输入法配置中加入 `org.mic.androidpc.ime/.MicAndroidPCInputMethodService`，并由桌面侧运行时负责建立对应的 LocalSocket 转发。

这个模块不修改 Android framework，也不依赖现成 Android 容器。它是 ROM 集成层的最小实现，方便在 LineageOS x86_64 产品中复用。
