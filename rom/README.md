# MIC-AndroidPC-Bridge LineageOS ROM

本目录把 LineageOS x86_64 PC 设备树作为 Android 基础，并加入 `MicAndroidIme`。不会把完整的 LineageOS 应用集合当作 MIC-AndroidPC-Bridge 的最终产品。`rom/profiles/minimal.mk` 是默认产品 profile，只保留桥接所需的系统基础和输入法模块。底座参考 `mateusseiboth/android_device_pc_x86_64` 的公开构建流程：LineageOS 24.0、`lineage_pc_x86_64-cp2a-userdebug`、本地 manifest、设备补丁和 `systemimage` 构建。

## 自动构建

宿主机需要安装 `repo`、Git、Python 3、AOSP 构建依赖和足够的磁盘空间。执行：

```bash
rom/build-lineage.sh
```

可通过环境变量调整路径和并行度：

```bash
LINEAGE_SRC_DIR=/build/lineage \
LINEAGE_OUT_DIR=/build/lineage/out/target/product/pc_x86_64 \
JOBS=8 \
rom/build-lineage.sh
```

默认使用最小 profile。启用可选 GApps 时：

```bash
MIC_ENABLE_GAPPS=1 rom/build-lineage.sh
```

启用前，构建树必须提供 `vendor/mic/gapps/gapps.mk`。仓库不存储 Google 二进制、密钥或下载器。桌面端的 `mic-androidpc-bridge settings gapps on|off` 管理软件开关；ROM 构建 profile 负责决定镜像中是否包含对应包。

脚本不会下载闭源 ARM 翻译器，也不会把签名密钥提交到 Git。成功后产物位于 `artifacts/mic-androidpc-system.img`。

## ARM 应用兼容

LineageOS x86_64 设备树公开说明的路线是：ARM64 使用 `libndk_translation`/Berberis，32 位 ARM 使用本地提供的 Houdini 组件。MIC-AndroidPC-Bridge 使用 `rom/arm_translation.mk` 固定 native bridge 属性：

- `lib64/libndk_translation.so` 存在时启用 ARM64 native bridge。
- `lib/libhoudini.so` 存在时启用 ARM32 native bridge。
- 两类二进制都由 ROM 构建者从有权使用的来源放入 `vendor/mic/arm_translation/`。
- 仓库不下载、分发或伪造闭源 Houdini 文件。

ARM64 翻译层的推荐来源是与目标 Android API 匹配的 Berberis/libndk_translation 构建。ARM32 若没有合法的 Houdini 组件，将保持未启用；只声明 ARM64 支持，避免系统对缺失库产生错误承诺。

## 产品接入

构建脚本把 `MicAndroidIme` 复制到源码树，并创建产品追加文件。正式设备树接入时需要把以下内容合并到产品 makefile：

```make
PRODUCT_PACKAGES += MicAndroidIme
$(call inherit-product-if-exists, vendor/mic/arm_translation/arm_translation.mk)
```

当前 CI 验证构建脚本、manifest、Soong 模块和 ARM 配置的结构。完整 ROM 构建需要具备 AOSP 构建环境的 runner，通常不适合普通 GitHub-hosted runner 的短时任务。
