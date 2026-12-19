# MIC-AndroidPC-Bridge native bridge contract.
# The translator artifacts are supplied by the ROM builder and are never downloaded
# or silently bundled by this repository.

MIC_ARM_TRANSLATION_DIR ?= vendor/mic/arm_translation

ifneq ($(wildcard $(MIC_ARM_TRANSLATION_DIR)/lib64/libndk_translation.so),)
PRODUCT_COPY_FILES += \
    $(MIC_ARM_TRANSLATION_DIR)/lib64/libndk_translation.so:$(TARGET_COPY_OUT_SYSTEM)/lib64/libndk_translation.so
PRODUCT_SYSTEM_PROPERTIES += \
    ro.dalvik.vm.native.bridge=libndk_translation.so \
    ro.enable.native.bridge.exec=1 \
    ro.dalvik.vm.isa.arm64=x86_64
endif

# ARM32 support is opt-in because Houdini is not redistributable.
ifneq ($(wildcard $(MIC_ARM_TRANSLATION_DIR)/lib/libhoudini.so),)
PRODUCT_COPY_FILES += \
    $(MIC_ARM_TRANSLATION_DIR)/lib/libhoudini.so:$(TARGET_COPY_OUT_SYSTEM)/lib/libhoudini.so
PRODUCT_SYSTEM_PROPERTIES += ro.dalvik.vm.isa.arm=x86
endif
